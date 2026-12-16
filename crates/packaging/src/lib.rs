#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DistributionKind {
    Installer,
    Portable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Architecture {
    X64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReleaseLayout {
    pub architecture: Architecture,
    pub executable: String,
    pub language_directory: String,
    pub theme_directory: String,
    pub addin_directory: String,
}

impl ReleaseLayout {
    pub fn x64() -> Self {
        Self {
            architecture: Architecture::X64,
            executable: "Ditto.exe".to_owned(),
            language_directory: "Language".to_owned(),
            theme_directory: "Themes".to_owned(),
            addin_directory: "Addins".to_owned(),
        }
    }

    pub fn portable_root(&self, kind: DistributionKind) -> &'static str {
        match kind {
            DistributionKind::Installer => "{app}",
            DistributionKind::Portable => ".",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpgradeContract {
    pub preserve_hkcu_preferences: bool,
    pub preserve_database_location: bool,
    pub preserve_user_app_data: bool,
    pub allow_same_directory_upgrade: bool,
}

impl Default for UpgradeContract {
    fn default() -> Self {
        Self {
            preserve_hkcu_preferences: true,
            preserve_database_location: true,
            preserve_user_app_data: true,
            allow_same_directory_upgrade: true,
        }
    }
}

pub fn validate_layout(layout: &ReleaseLayout) -> Result<(), &'static str> {
    if layout.architecture != Architecture::X64 {
        return Err("only the x64 release layout is supported by this phase");
    }
    if layout.executable.is_empty()
        || layout.language_directory.is_empty()
        || layout.theme_directory.is_empty()
        || layout.addin_directory.is_empty()
    {
        return Err("release layout contains an empty required path");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x64_layout_is_valid_and_preserves_resource_directories() {
        let layout = ReleaseLayout::x64();
        assert_eq!(validate_layout(&layout), Ok(()));
        assert_eq!(layout.executable, "Ditto.exe");
        assert_eq!(layout.language_directory, "Language");
        assert_eq!(layout.theme_directory, "Themes");
        assert_eq!(layout.addin_directory, "Addins");
    }

    #[test]
    fn portable_and_installer_root_contract_are_distinct() {
        let layout = ReleaseLayout::x64();
        assert_eq!(layout.portable_root(DistributionKind::Portable), ".");
        assert_eq!(layout.portable_root(DistributionKind::Installer), "{app}");
    }

    #[test]
    fn upgrade_contract_preserves_user_state_by_default() {
        let contract = UpgradeContract::default();
        assert!(contract.preserve_hkcu_preferences);
        assert!(contract.preserve_database_location);
        assert!(contract.preserve_user_app_data);
        assert!(contract.allow_same_directory_upgrade);
    }
}
