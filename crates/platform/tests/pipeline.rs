//! What the bus promises, asserted with doubles.
//!
//! These are the claims ADR-0002 D2, ADR-0013 and ADR-0021 make. Each one is a
//! sentence somebody will rely on later, so each one is a test.

use delonix_ui_platform::behaviors::Refused;
use delonix_ui_platform::{
    Admission, AuditRecord, AuditSink, Bus, Caller, CallerKind, Command, CommandHandler,
    Completion, Decision, Described, Descriptor, Effect, Outcome, RecordId, ScopeCheck, Validated,
};
use seiva_ports::{PortResult, Scope, UnitOfWork};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

// ---------------------------------------------------------------------------
// A recorder every double writes to, so the ORDER is observable and not implied.
// ---------------------------------------------------------------------------
type Log = Arc<Mutex<Vec<String>>>;
/// What the sink holds: the command's name, and its outcome once patched.
type Written = Arc<Mutex<Vec<(String, Option<Completion>)>>>;

fn note(log: &Log, what: &str) {
    log.lock().unwrap().push(what.to_string());
}

// ----- the command ---------------------------------------------------------

struct RestartContainer {
    name: String,
}

impl Command for RestartContainer {
    type Output = &'static str;
}

impl Described for RestartContainer {
    fn descriptor(&self) -> Descriptor {
        Descriptor::new(
            "container.restart",
            "environment/ao-luanda-1",
            Effect::Mutate,
        )
        .with("name", self.name.clone())
    }
}

impl Validated for RestartContainer {
    fn validate(&self) -> PortResult<()> {
        if self.name.is_empty() {
            return Err("a container name is required".into());
        }
        Ok(())
    }
}

// ----- the doubles ---------------------------------------------------------

#[derive(Clone)]
struct Handler {
    log: Log,
    fail: bool,
}

impl CommandHandler<RestartContainer> for Handler {
    async fn handle(&self, _cmd: RestartContainer) -> PortResult<&'static str> {
        note(&self.log, "handler");
        if self.fail {
            return Err("the node refused".into());
        }
        Ok("restarted")
    }
}

#[derive(Clone)]
struct Check {
    log: Log,
    decision: Decision,
}

#[async_trait::async_trait]
impl ScopeCheck for Check {
    async fn decide(&self, _c: &Caller, _w: &Descriptor) -> PortResult<Decision> {
        note(&self.log, "authz");
        Ok(self.decision.clone())
    }
}

/// The no-op admission of slice 0.3 (ADR-0021 D1): allows everything, and is in
/// the chain so that slice 3.1 replaces a body rather than threading a new step
/// through every call site.
#[derive(Clone)]
struct AllowAll {
    log: Log,
}

#[async_trait::async_trait]
impl Admission for AllowAll {
    async fn admit(&self, _c: &Caller, _w: &Descriptor) -> PortResult<Decision> {
        note(&self.log, "admission");
        Ok(Decision::Allow)
    }
}

#[derive(Clone, Default)]
struct Sink {
    log: Log,
    written: Written,
}

#[async_trait::async_trait]
impl AuditSink for Sink {
    async fn begin(&self, record: &AuditRecord) -> PortResult<RecordId> {
        note(&self.log, "audit:begin");
        let mut w = self.written.lock().unwrap();
        w.push((record.what.name.to_string(), None));
        Ok(RecordId(format!("r{}", w.len() - 1)))
    }
    async fn finish(&self, id: &RecordId, completion: &Completion) -> PortResult<()> {
        note(&self.log, "audit:finish");
        let i: usize = id.0[1..].parse().unwrap();
        self.written.lock().unwrap()[i].1 = Some(completion.clone());
        Ok(())
    }
}

/// A unit of work that runs the body and records the scope it was opened under,
/// so the tenant scope is asserted rather than assumed.
#[derive(Clone, Default)]
struct Uow {
    log: Log,
    scopes: Arc<Mutex<Vec<Scope>>>,
}

impl UnitOfWork for Uow {
    fn transaction<'a, T, F, Fut>(
        &'a self,
        scope: Scope,
        work: F,
    ) -> Pin<Box<dyn Future<Output = PortResult<T>> + Send + 'a>>
    where
        F: FnOnce() -> Fut + Send + 'a,
        Fut: Future<Output = PortResult<T>> + Send + 'a,
        T: Send + 'a,
    {
        self.scopes.lock().unwrap().push(scope);
        note(&self.log, "tx:open");
        Box::pin(async move {
            let r = work().await;
            note(
                &self.log,
                if r.is_ok() {
                    "tx:commit"
                } else {
                    "tx:rollback"
                },
            );
            r
        })
    }
}

// ----- the harness ---------------------------------------------------------

struct Fixture {
    log: Log,
    sink: Sink,
    uow: Uow,
    bus: Bus<Check, AllowAll, Sink, Uow>,
    handler: Handler,
}

fn fixture(decision: Decision, handler_fails: bool) -> Fixture {
    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let sink = Sink {
        log: log.clone(),
        ..Default::default()
    };
    let uow = Uow {
        log: log.clone(),
        ..Default::default()
    };
    Fixture {
        bus: Bus::new(
            Check {
                log: log.clone(),
                decision,
            },
            AllowAll { log: log.clone() },
            sink.clone(),
            uow.clone(),
        ),
        handler: Handler {
            log: log.clone(),
            fail: handler_fails,
        },
        log,
        sink,
        uow,
    }
}

fn operator() -> Caller {
    Caller::new(CallerKind::User, "u-1", "org-alfa", "s-1")
}

fn steps(log: &Log) -> Vec<String> {
    log.lock().unwrap().clone()
}

// ---------------------------------------------------------------------------
// The claims
// ---------------------------------------------------------------------------

#[tokio::test]
async fn the_chain_runs_in_the_order_adr_0021_fixed() {
    let f = fixture(Decision::Allow, false);
    let out = f
        .bus
        .send(
            Some(operator()),
            f.handler.clone(),
            RestartContainer { name: "web".into() },
        )
        .await
        .expect("allowed");

    assert_eq!(out, "restarted");
    assert_eq!(
        steps(&f.log),
        [
            "audit:begin", // outside everything that can refuse
            "authz",       // ADR-0005 D3
            "admission",   // ADR-0014, no-op in this slice
            "tx:open",     // Seiva's Transactional
            "handler",
            "tx:commit",
            "audit:finish",
        ]
    );
}

#[tokio::test]
async fn a_refusal_is_recorded_and_the_handler_never_runs() {
    let f = fixture(
        Decision::deny("rbac.role", "a viewer may not restart a container"),
        false,
    );
    let err = f
        .bus
        .send(
            Some(operator()),
            f.handler.clone(),
            RestartContainer { name: "web".into() },
        )
        .await
        .expect_err("denied");

    assert!(matches!(
        err.downcast_ref::<Refused>(),
        Some(Refused::Forbidden { rule, .. }) if *rule == "rbac.role"
    ));
    let s = steps(&f.log);
    assert!(
        !s.contains(&"handler".to_string()),
        "the handler ran anyway"
    );
    assert!(
        !s.contains(&"tx:open".to_string()),
        "a transaction was opened for a refusal"
    );
    // The point of the ordering: the attempt is on the record. And the record
    // says WHICH gate refused — `deny:rbac.role` with admission `not reached`,
    // because a command stopped by authorization never reached admission and a
    // log that claimed otherwise would be inventing a decision.
    let written = f.sink.written.lock().unwrap().clone();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].0, "container.restart");
    let completion = written[0].1.clone().expect("the record was completed");
    assert_eq!(completion.outcome, Outcome::Refused);
    assert_eq!(completion.authz, "deny:rbac.role");
    assert_eq!(completion.admission, "not reached");
    assert!(
        completion.detail.is_some(),
        "a refusal with no reason is not an audit record"
    );
}

#[tokio::test]
async fn a_failed_handler_still_leaves_a_record_and_rolls_back() {
    let f = fixture(Decision::Allow, true);
    let _ = f
        .bus
        .send(
            Some(operator()),
            f.handler.clone(),
            RestartContainer { name: "web".into() },
        )
        .await
        .expect_err("the handler failed");

    assert!(steps(&f.log).contains(&"tx:rollback".to_string()));
    // Written before the effect, patched after: the rollback cannot erase it,
    // because the sink is outside the transaction (ADR-0021 D2). Both gates
    // allowed; what broke was the work, and the record keeps the difference.
    let written = f.sink.written.lock().unwrap().clone();
    assert_eq!(
        written,
        vec![(
            "container.restart".to_string(),
            Some(Completion {
                outcome: Outcome::Failed,
                authz: "allow".into(),
                admission: "allow".into(),
                detail: Some("the node refused".into()),
            })
        )]
    );
}

#[tokio::test]
async fn without_an_identity_nothing_runs_at_all() {
    let f = fixture(Decision::Allow, false);
    let err = f
        .bus
        .send(
            None,
            f.handler.clone(),
            RestartContainer { name: "web".into() },
        )
        .await
        .expect_err("no caller");

    assert!(matches!(
        err.downcast_ref::<Refused>(),
        Some(Refused::NoIdentity)
    ));
    assert!(
        steps(&f.log).is_empty(),
        "something ran without a caller: {:?}",
        steps(&f.log)
    );
}

#[tokio::test]
async fn validation_runs_before_the_transaction_opens() {
    let f = fixture(Decision::Allow, false);
    let err = f
        .bus
        .send(
            Some(operator()),
            f.handler.clone(),
            RestartContainer {
                name: String::new(),
            },
        )
        .await
        .expect_err("invalid");

    assert!(err.to_string().contains("container name"));
    let s = steps(&f.log);
    assert!(
        !s.contains(&"tx:open".to_string()),
        "a malformed command opened a transaction"
    );
    assert!(!s.contains(&"handler".to_string()));
}

#[tokio::test]
async fn the_transaction_is_opened_for_the_callers_own_organisation() {
    let f = fixture(Decision::Allow, false);
    f.bus
        .send(
            Some(operator()),
            f.handler.clone(),
            RestartContainer { name: "web".into() },
        )
        .await
        .expect("allowed");

    let scopes = f.uow.scopes.lock().unwrap().clone();
    assert_eq!(scopes.len(), 1);
    assert_eq!(
        scopes[0].tenant_id().map(ToString::to_string),
        Some("org-alfa".to_string()),
        "a command must run scoped to its caller's organisation, never globally"
    );
}

#[tokio::test]
async fn only_a_platform_caller_gets_the_cross_tenant_scope() {
    let f = fixture(Decision::Allow, false);
    f.bus
        .send(
            Some(operator().as_platform()),
            f.handler.clone(),
            RestartContainer { name: "web".into() },
        )
        .await
        .expect("allowed");

    assert!(
        matches!(f.uow.scopes.lock().unwrap()[0], Scope::Global),
        "the platform escape (ADR-0004 D5) did not reach the unit of work"
    );
}

#[tokio::test]
async fn an_unavailable_authorization_check_denies() {
    // Fail closed (ADR-0005 D3, seiva ADR-0019): a checker that errors must not
    // be read as a pass.
    #[derive(Clone)]
    struct Broken;
    #[async_trait::async_trait]
    impl ScopeCheck for Broken {
        async fn decide(&self, _c: &Caller, _w: &Descriptor) -> PortResult<Decision> {
            Err("the permission store is unreachable".into())
        }
    }

    let log: Log = Arc::new(Mutex::new(Vec::new()));
    let sink = Sink {
        log: log.clone(),
        ..Default::default()
    };
    let bus = Bus::new(
        Broken,
        AllowAll { log: log.clone() },
        sink,
        Uow {
            log: log.clone(),
            ..Default::default()
        },
    );
    let handler = Handler {
        log: log.clone(),
        fail: false,
    };

    let err = bus
        .send(
            Some(operator()),
            handler,
            RestartContainer { name: "web".into() },
        )
        .await
        .expect_err("an unavailable check must deny");

    assert!(matches!(
        err.downcast_ref::<Refused>(),
        Some(Refused::Forbidden { .. })
    ));
    assert!(!steps(&log).contains(&"handler".to_string()));
}
