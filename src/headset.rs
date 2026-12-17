//! Which PICO headset is connected, from the device name it reports (`DeviceInfo.device_name`:
//! a codename such as "swan", a product code such as "A9210", or a product name).
//!
//! Per-headset behaviour (controller pose offsets, what SteamVR is told, future quirks) hangs
//! off [`HeadsetModel`] so that supporting another headset is one match arm.

use crate::vr::controller_offset::ControllerModel;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeadsetModel {
    /// PICO Space Pro ("swan", product code B3110).
    PicoSpacePro,
    /// PICO 4 Ultra (product code A9210; "P4U").
    Pico4Ultra,
    /// PICO 4 / PICO 4 Pro.
    Pico4,
    PicoNeo3,
    PicoNeo2,
    /// Not recognised: behave like the official PC driver does for unknown names.
    #[default]
    Unknown,
}

impl HeadsetModel {
    pub fn from_device_name(name: &str) -> Self {
        let lower = name.trim().to_ascii_lowercase();
        let has = |s: &str| lower.contains(s);
        // Product codes and codenames first: "B3110" contains a '3' that the official driver's
        // digit matching would take for a Neo 3.
        if has("swan") || has("b3110") || has("space pro") {
            Self::PicoSpacePro
        } else if has("4 ultra") || has("a9210") || lower == "p4u" {
            Self::Pico4Ultra
        } else if has("neo3") || has("neo 3") {
            Self::PicoNeo3
        } else if has("neo2") || has("neo 2") {
            Self::PicoNeo2
        } else if has("pico 4") || has("a8150") || has("a8110") {
            Self::Pico4
        } else {
            Self::Unknown
        }
    }

    /// The name SteamVR shows and reports (`Prop_ModelNumber_String`).
    pub fn display_name(self) -> &'static str {
        match self {
            Self::PicoSpacePro => "PICO Space Pro",
            Self::Pico4Ultra => "PICO 4 Ultra",
            Self::Pico4 => "PICO 4",
            Self::PicoNeo3 => "PICO Neo 3",
            Self::PicoNeo2 => "PICO Neo 2",
            Self::Unknown => "PICO",
        }
    }

    /// Controller family for the official pose offsets. Unknown headsets use the official
    /// driver's own name matching.
    pub fn controller_model(self, device_name: &str) -> ControllerModel {
        match self {
            Self::PicoSpacePro | Self::Pico4Ultra => ControllerModel::Pico4S,
            Self::Pico4 => ControllerModel::Pico4,
            Self::PicoNeo3 => ControllerModel::Neo3,
            Self::PicoNeo2 => ControllerModel::Neo2,
            Self::Unknown => ControllerModel::from_device_name(device_name),
        }
    }
}

/// Which PICO Connect protocol a headset speaks.
///
/// The headset's own PICO Connect version (`PICOConnectAppInfo`) only arrives in
/// `ConnectToExternalDeviceRequest`, after it has already checked ours, so the protocol is
/// inferred from the model and from how the TCP connection was established.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PeerProtocol {
    /// PICO Connect 20.x (PICO Space Pro): `PRC1` reconnect hello, 60-byte video header,
    /// clock sync.
    #[default]
    Modern,
    /// PICO Connect 10.6.x (PICO 4, PICO 4 Ultra): no `PRC1`, 48-byte video header, no
    /// outbound clock sync, and it only accepts a host whose version starts with `10.6`.
    Connect10,
}

impl PeerProtocol {
    /// The version we report in `PICOConnectAppInfo`. 10.6.x compares the first two parts.
    pub fn app_version_name(self) -> &'static str {
        match self {
            Self::Modern => "20.6.7.8",
            Self::Connect10 => "10.6.7",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Modern => "PICO Connect 20",
            Self::Connect10 => "PICO Connect 10.6",
        }
    }
}

/// The user's protocol choice. `Auto` picks per headset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtocolMode {
    #[default]
    Auto,
    Modern,
    Connect10,
}

impl ProtocolMode {
    /// Resolve the protocol for one headset. `prc1_rejected` is set when the headset dropped
    /// a connection that started with the `PRC1` hello, which only 20.x understands.
    pub fn resolve(self, model: HeadsetModel, prc1_rejected: bool) -> PeerProtocol {
        match self {
            Self::Modern => PeerProtocol::Modern,
            Self::Connect10 => PeerProtocol::Connect10,
            Self::Auto => model.protocol().unwrap_or(if prc1_rejected {
                PeerProtocol::Connect10
            } else {
                PeerProtocol::Modern
            }),
        }
    }
}

impl HeadsetModel {
    /// The protocol this model's PICO Connect speaks, where that is known: the PICO 4 was
    /// tested on 10.6.6 (upstream PR #9) and the PICO 4 Ultra on 10.6.6 (stevessr fork).
    pub fn protocol(self) -> Option<PeerProtocol> {
        match self {
            Self::PicoSpacePro => Some(PeerProtocol::Modern),
            Self::Pico4 | Self::Pico4Ultra => Some(PeerProtocol::Connect10),
            Self::PicoNeo3 | Self::PicoNeo2 | Self::Unknown => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_follows_the_model_then_the_prc1_outcome() {
        use PeerProtocol::*;
        let auto = ProtocolMode::Auto;
        assert_eq!(
            auto.resolve(HeadsetModel::from_device_name("swan"), true),
            Modern
        );
        assert_eq!(
            auto.resolve(HeadsetModel::from_device_name("PICO 4"), false),
            Connect10
        );
        assert_eq!(
            auto.resolve(HeadsetModel::from_device_name("A9210"), false),
            Connect10
        );
        assert_eq!(auto.resolve(HeadsetModel::Unknown, false), Modern);
        assert_eq!(auto.resolve(HeadsetModel::Unknown, true), Connect10);
        assert_eq!(
            ProtocolMode::Modern.resolve(HeadsetModel::Pico4, true),
            Modern
        );
        assert_eq!(
            ProtocolMode::Connect10.resolve(HeadsetModel::PicoSpacePro, false),
            Connect10
        );
        assert!(Connect10.app_version_name().starts_with("10.6."));
    }

    #[test]
    fn recognises_headsets_by_codename_code_and_name() {
        assert_eq!(
            HeadsetModel::from_device_name("swan"),
            HeadsetModel::PicoSpacePro
        );
        assert_eq!(
            HeadsetModel::from_device_name("B3110"),
            HeadsetModel::PicoSpacePro
        );
        assert_eq!(
            HeadsetModel::from_device_name("PICO 4 Ultra"),
            HeadsetModel::Pico4Ultra
        );
        assert_eq!(
            HeadsetModel::from_device_name("A9210"),
            HeadsetModel::Pico4Ultra
        );
        assert_eq!(
            HeadsetModel::from_device_name("P4U"),
            HeadsetModel::Pico4Ultra
        );
        assert_eq!(
            HeadsetModel::from_device_name("PICO 4"),
            HeadsetModel::Pico4
        );
        assert_eq!(
            HeadsetModel::from_device_name("Pico Neo3 Link"),
            HeadsetModel::PicoNeo3
        );
        assert_eq!(
            HeadsetModel::from_device_name("something new"),
            HeadsetModel::Unknown
        );
    }

    #[test]
    fn space_pro_uses_the_4_ultra_controller_offsets() {
        // Not the Neo 3 ones its product code's '3' would pick in the official driver.
        assert_eq!(
            HeadsetModel::from_device_name("B3110").controller_model("B3110"),
            ControllerModel::Pico4S
        );
        assert_eq!(
            ControllerModel::from_device_name("B3110"),
            ControllerModel::Neo3
        );
    }
}
