//! The systemd user manager over D-Bus, through the interfaces of org.freedesktop.systemd1(5).

use serde::Serialize;
use serde::de::DeserializeOwned;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Type};

use super::{Systemd, UnitState};
use crate::engine::error::Error;

const DESTINATION: &str = "org.freedesktop.systemd1";
const MANAGER_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER: &str = "org.freedesktop.systemd1.Manager";
const UNIT: &str = "org.freedesktop.systemd1.Unit";
const SERVICE: &str = "org.freedesktop.systemd1.Service";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const NO_SUCH_UNIT: &str = "org.freedesktop.systemd1.NoSuchUnit";

/// The job mode that replaces any conflicting queued job, as `systemctl start` uses.
const MODE: &str = "replace";

/// A symbolic link that enabling or disabling a unit file created or removed.
type Changes = Vec<(String, String, String)>;

pub struct Dbus {
    connection: Connection,
}

impl Dbus {
    /// Connects to the session bus, on which the user manager is reachable.
    pub async fn session() -> Result<Self, Error> {
        Connection::session()
            .await
            .map(Self::new)
            .map_err(Error::Dbus)
    }

    pub fn new(connection: Connection) -> Self {
        Self { connection }
    }

    async fn call<B, R>(
        &self,
        unit: &str,
        path: &str,
        interface: &str,
        method: &str,
        body: &B,
    ) -> Result<R, Error>
    where
        B: Serialize + Type + Sync,
        R: DeserializeOwned + Type,
    {
        let error = |error| match error {
            zbus::Error::MethodError(name, _, _) if name.as_str() == NO_SUCH_UNIT => {
                Error::NoSuchUnit {
                    name: unit.to_owned(),
                }
            }
            error => Error::Dbus(error),
        };
        let reply = self
            .connection
            .call_method(Some(DESTINATION), path, Some(interface), method, body)
            .await
            .map_err(error)?;
        reply.body().deserialize().map_err(error)
    }

    async fn manager<B, R>(&self, unit: &str, method: &str, body: &B) -> Result<R, Error>
    where
        B: Serialize + Type + Sync,
        R: DeserializeOwned + Type,
    {
        self.call(unit, MANAGER_PATH, MANAGER, method, body).await
    }

    async fn property<T>(
        &self,
        unit: &str,
        path: &str,
        interface: &str,
        name: &str,
    ) -> Result<T, Error>
    where
        T: TryFrom<OwnedVariant, Error = zbus::Error>,
    {
        let value: OwnedVariant = self
            .call(unit, path, PROPERTIES, "Get", &(interface, name))
            .await?;
        T::try_from(value).map_err(Error::Dbus)
    }
}

impl Systemd for Dbus {
    async fn daemon_reload(&self) -> Result<(), Error> {
        self.manager("", "Reload", &()).await
    }

    async fn state(&self, unit: &str) -> Result<UnitState, Error> {
        let path: OwnedObjectPath = self.manager(unit, "LoadUnit", &(unit,)).await?;
        let active_state = self.property(unit, &path, UNIT, "ActiveState").await?;
        let sub_state = self.property(unit, &path, UNIT, "SubState").await?;
        let pid = if unit.ends_with(".service") {
            Some(
                self.property::<u32>(unit, &path, SERVICE, "MainPID")
                    .await?,
            )
            .filter(|&pid| pid != 0)
        } else {
            None
        };
        Ok(UnitState {
            active_state,
            sub_state,
            pid,
        })
    }

    async fn enable(&self, unit: &str) -> Result<bool, Error> {
        let (_, changes): (bool, Changes) = self
            .manager(unit, "EnableUnitFiles", &(&[unit][..], false, false))
            .await?;
        Ok(!changes.is_empty())
    }

    async fn disable(&self, unit: &str) -> Result<bool, Error> {
        let changes: Changes = self
            .manager(unit, "DisableUnitFiles", &(&[unit][..], false))
            .await?;
        Ok(!changes.is_empty())
    }

    async fn start(&self, unit: &str) -> Result<(), Error> {
        let _job: OwnedObjectPath = self.manager(unit, "StartUnit", &(unit, MODE)).await?;
        Ok(())
    }

    async fn stop(&self, unit: &str) -> Result<(), Error> {
        let _job: OwnedObjectPath = self.manager(unit, "StopUnit", &(unit, MODE)).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;

    use zbus::connection::Builder;
    use zbus::{Guid, ObjectPath, interface};

    use super::*;

    const WEB: &str = "/org/freedesktop/systemd1/unit/web_2eservice";
    const TICK: &str = "/org/freedesktop/systemd1/unit/tick_2etimer";
    const JOB: &str = "/org/freedesktop/systemd1/job/1";

    #[derive(Debug, zbus::DBusError)]
    #[zbus(prefix = "org.freedesktop.systemd1")]
    enum ManagerError {
        #[zbus(error)]
        ZBus(zbus::Error),
        NoSuchUnit(String),
        InvalidArgs(String),
    }

    /// A manager that knows `web.service` and `tick.timer`, in which only `web.service` has
    /// links to change, and which rejects the arguments that `systemctl` would not pass.
    struct Manager {
        units: [(&'static str, &'static str); 2],
        linked: &'static str,
    }

    impl Manager {
        fn find(&self, name: &str) -> Result<OwnedObjectPath, ManagerError> {
            self.units
                .iter()
                .find(|(unit, _)| *unit == name)
                .map(|(_, unit_path)| path(unit_path))
                .ok_or_else(|| ManagerError::NoSuchUnit(name.to_owned()))
        }

        fn changes(&self, files: Vec<String>) -> Changes {
            files
                .into_iter()
                .filter(|file| file == self.linked)
                .map(|file| ("symlink".to_owned(), format!("/wants/{file}"), file))
                .collect()
        }

        fn job(&self, name: &str, mode: &str) -> Result<OwnedObjectPath, ManagerError> {
            if mode != MODE {
                return Err(ManagerError::InvalidArgs(mode.to_owned()));
            }
            self.find(name).map(|_| path(JOB))
        }
    }

    #[interface(name = "org.freedesktop.systemd1.Manager")]
    impl Manager {
        fn load_unit(&self, name: &str) -> Result<OwnedObjectPath, ManagerError> {
            self.find(name)
        }

        fn reload(&self) -> Result<(), ManagerError> {
            self.find(self.linked).map(|_| ())
        }

        fn enable_unit_files(
            &self,
            files: Vec<String>,
            runtime: bool,
            force: bool,
        ) -> Result<(bool, Changes), ManagerError> {
            if runtime || force {
                return Err(ManagerError::InvalidArgs("runtime or force".to_owned()));
            }
            Ok((true, self.changes(files)))
        }

        fn disable_unit_files(
            &self,
            files: Vec<String>,
            runtime: bool,
        ) -> Result<Changes, ManagerError> {
            if runtime {
                return Err(ManagerError::InvalidArgs("runtime".to_owned()));
            }
            Ok(self.changes(files))
        }

        fn start_unit(&self, name: &str, mode: &str) -> Result<OwnedObjectPath, ManagerError> {
            self.job(name, mode)
        }

        fn stop_unit(&self, name: &str, mode: &str) -> Result<OwnedObjectPath, ManagerError> {
            self.job(name, mode)
        }
    }

    struct UnitObject {
        active_state: &'static str,
        sub_state: &'static str,
    }

    #[interface(name = "org.freedesktop.systemd1.Unit")]
    impl UnitObject {
        #[zbus(property)]
        fn active_state(&self) -> String {
            self.active_state.to_owned()
        }

        #[zbus(property)]
        fn sub_state(&self) -> String {
            self.sub_state.to_owned()
        }
    }

    struct ServiceObject {
        main_pid: u32,
    }

    #[interface(name = "org.freedesktop.systemd1.Service")]
    impl ServiceObject {
        #[zbus(property, name = "MainPID")]
        fn main_pid(&self) -> u32 {
            self.main_pid
        }
    }

    fn path(path: &str) -> OwnedObjectPath {
        ObjectPath::try_from(path).unwrap().into()
    }

    /// The adapter, connected peer to peer to the manager above.
    async fn connect() -> (Dbus, Connection) {
        let (server, client) = UnixStream::pair().unwrap();
        let server = Builder::unix_stream(server)
            .server(Guid::generate())
            .p2p()
            .serve_at(
                MANAGER_PATH,
                Manager {
                    units: [("web.service", WEB), ("tick.timer", TICK)],
                    linked: "web.service",
                },
            )
            .serve_at(
                WEB,
                UnitObject {
                    active_state: "active",
                    sub_state: "running",
                },
            )
            .serve_at(WEB, ServiceObject { main_pid: 42 })
            .serve_at(
                TICK,
                UnitObject {
                    active_state: "active",
                    sub_state: "waiting",
                },
            )
            .build();
        let client = Builder::unix_stream(client).p2p().build();
        let (server, client) = tokio::try_join!(server, client).unwrap();
        (Dbus::new(client), server)
    }

    #[tokio::test]
    async fn state_reads_the_unit_and_service_properties() {
        let (dbus, _server) = connect().await;
        let cases = [
            ("web.service", "active", "running", Some(42)),
            ("tick.timer", "active", "waiting", None),
        ];
        for (unit, active_state, sub_state, pid) in cases {
            assert_eq!(
                dbus.state(unit).await.unwrap(),
                UnitState {
                    active_state: active_state.into(),
                    sub_state: sub_state.into(),
                    pid,
                },
                "{unit}"
            );
        }
    }

    #[tokio::test]
    async fn enable_and_disable_report_whether_links_changed() {
        let (dbus, _server) = connect().await;
        assert_eq!(
            (
                dbus.enable("web.service").await.unwrap(),
                dbus.enable("tick.timer").await.unwrap(),
                dbus.disable("web.service").await.unwrap(),
                dbus.disable("tick.timer").await.unwrap(),
            ),
            (true, false, true, false)
        );
    }

    #[tokio::test]
    async fn jobs_and_reloads_succeed_for_known_units() {
        let (dbus, _server) = connect().await;
        dbus.daemon_reload().await.unwrap();
        dbus.start("web.service").await.unwrap();
        dbus.stop("tick.timer").await.unwrap();
    }

    #[tokio::test]
    async fn an_unknown_unit_is_no_such_unit() {
        let (dbus, _server) = connect().await;
        for result in [
            dbus.state("gone.service").await.map(|_| ()),
            dbus.start("gone.service").await,
            dbus.stop("gone.service").await,
        ] {
            assert!(
                matches!(result, Err(Error::NoSuchUnit { .. })),
                "{result:?}"
            );
        }
    }

    #[tokio::test]
    async fn other_failures_are_dbus_errors() {
        let (dbus, _server) = connect().await;
        let missing_interface = dbus
            .property::<String>("x", MANAGER_PATH, UNIT, "ActiveState")
            .await;
        let wrong_type = dbus.property::<u32>("x", WEB, UNIT, "ActiveState").await;
        for result in [missing_interface.map(|_| ()), wrong_type.map(|_| ())] {
            assert!(matches!(result, Err(Error::Dbus(_))), "{result:?}");
        }
    }
}
