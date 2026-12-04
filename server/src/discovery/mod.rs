use anyhow::Context;
use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};

use crate::deck::ServerSettings;

pub const SERVICE_TYPE: &str = "_pocketdeck._tcp.local.";

pub struct Advertisement(ServiceDaemon);

impl Drop for Advertisement {
    fn drop(&mut self) {
        let _ = self.0.shutdown();
    }
}

pub fn advertise(settings: &ServerSettings) -> anyhow::Result<Advertisement> {
    let computer = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "pc".to_owned());
    let host_name = format!("{}.local.", sanitize_host_label(&computer));
    let daemon = ServiceDaemon::new().context("starting mDNS responder")?;
    daemon.disable_interface(IfKind::IPv6).context("restricting mDNS to IPv4")?;
    let listens_everywhere = settings.bind.is_unspecified();
    let address = if listens_everywhere { String::new() } else { settings.bind.to_string() };
    let mut info = ServiceInfo::new(
        SERVICE_TYPE,
        &format!("PocketDeck on {computer}"),
        &host_name,
        &address,
        settings.port,
        None::<std::collections::HashMap<String, String>>,
    )
    .context("describing mDNS service")?;
    if listens_everywhere {
        info = info.enable_addr_auto();
    }
    daemon.register(info).context("registering mDNS service")?;
    Ok(Advertisement(daemon))
}

fn sanitize_host_label(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use mdns_sd::ServiceEvent;

    use super::*;

    #[test]
    fn host_labels_contain_only_dns_safe_characters() {
        assert_eq!(sanitize_host_label("MY PC_01"), "MY-PC-01");
    }

    #[test]
    fn advertised_service_can_be_browsed_on_the_same_machine() {
        let settings = ServerSettings { bind: [0, 0, 0, 0].into(), port: 48799, virtual_display: None };
        let _advertisement = advertise(&settings).unwrap();
        let browser = ServiceDaemon::new().unwrap();
        let events = browser.browse(SERVICE_TYPE).unwrap();
        let resolved = std::iter::from_fn(|| events.recv_timeout(Duration::from_secs(8)).ok())
            .find_map(|event| match event {
                ServiceEvent::ServiceResolved(info) if info.get_port() == 48799 => Some(info),
                _ => None,
            })
            .expect("service resolved");
        assert!(!resolved.get_addresses().is_empty());
        let _ = browser.shutdown();
    }
}
