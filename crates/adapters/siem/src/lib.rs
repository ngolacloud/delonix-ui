//! Audit export sinks: syslog/CEF, OTel logs, webhook (ADR-0013 D5).
//!
//! Delivery is durable and fenced (seiva ADR-0050): a SIEM down for a day loses no
//! record and blocks no command. Export lag is a health metric with an alert,
//! because an audit export that quietly fell behind is an audit you do not have.
