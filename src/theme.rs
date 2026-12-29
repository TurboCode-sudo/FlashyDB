use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeId {
    #[default]
    Dark,
    Light,
    TokyoNight,
    CatppuccinMocha,
    CatppuccinLatte,
    Dracula,
    Nord,
    GruvboxDark,
    OneDark,
    SolarizedDark,
    SolarizedLight,
    RosePine,
    EverforestDark,
    Kanagawa,
    MonokaiPro,
    GitHubDark,
    NightOwl,
    SynthWave84,
    AyuMirage,
    MaterialOcean,
    Cobalt2,
    Horizon,
    Vesper,
    NordLight,
    MidnightAurora,
    CyberpunkNeon,
    SunsetGlow,
    Palenight,
    ShadesOfPurple,
    Poimandres,
    Oxocarbon,
    OceanBreeze,
    MatchaLight,
    SakuraLight,
    LavenderFrost,
    RosePineDawn,
    PaperMinimal,
    PeachSorbet,
    MintFrost,
    ObsidianGold,
    EmeraldNight,
    CrimsonVelvet,
    DeepSpace,
    ArcticAbyss,
    AmberDusk,
    Moonlight,
    CarbonTeal,
    PlumTwilight,
}

impl ThemeId {
    pub const ALL: &'static [ThemeId] = &[
        // Light themes (12)
        ThemeId::Light,
        ThemeId::CatppuccinLatte,
        ThemeId::SolarizedLight,
        ThemeId::NordLight,
        ThemeId::OceanBreeze,
        ThemeId::MatchaLight,
        ThemeId::SakuraLight,
        ThemeId::LavenderFrost,
        ThemeId::RosePineDawn,
        ThemeId::PaperMinimal,
        ThemeId::PeachSorbet,
        ThemeId::MintFrost,
        // Dark themes (36)
        ThemeId::Dark,
        ThemeId::TokyoNight,
        ThemeId::CatppuccinMocha,
        ThemeId::Dracula,
        ThemeId::Nord,
        ThemeId::GruvboxDark,
        ThemeId::OneDark,
        ThemeId::SolarizedDark,
        ThemeId::RosePine,
        ThemeId::EverforestDark,
        ThemeId::Kanagawa,
        ThemeId::MonokaiPro,
        ThemeId::GitHubDark,
        ThemeId::NightOwl,
        ThemeId::SynthWave84,
        ThemeId::AyuMirage,
        ThemeId::MaterialOcean,
        ThemeId::Cobalt2,
        ThemeId::Horizon,
        ThemeId::Vesper,
        ThemeId::MidnightAurora,
        ThemeId::CyberpunkNeon,
        ThemeId::SunsetGlow,
        ThemeId::Palenight,
        ThemeId::ShadesOfPurple,
        ThemeId::Poimandres,
        ThemeId::Oxocarbon,
        ThemeId::ObsidianGold,
        ThemeId::EmeraldNight,
        ThemeId::CrimsonVelvet,
        ThemeId::DeepSpace,
        ThemeId::ArcticAbyss,
        ThemeId::AmberDusk,
        ThemeId::Moonlight,
        ThemeId::CarbonTeal,
        ThemeId::PlumTwilight,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ThemeId::Dark => "Dark",
            ThemeId::Light => "Light",
            ThemeId::TokyoNight => "Tokyo Night",
            ThemeId::CatppuccinMocha => "Catppuccin Mocha",
            ThemeId::CatppuccinLatte => "Catppuccin Latte",
            ThemeId::Dracula => "Dracula",
            ThemeId::Nord => "Nord",
            ThemeId::GruvboxDark => "Gruvbox Dark",
            ThemeId::OneDark => "One Dark",
            ThemeId::SolarizedDark => "Solarized Dark",
            ThemeId::SolarizedLight => "Solarized Light",
            ThemeId::RosePine => "Rose Pine",
            ThemeId::EverforestDark => "Everforest Dark",
            ThemeId::Kanagawa => "Kanagawa",
            ThemeId::MonokaiPro => "Monokai Pro",
            ThemeId::GitHubDark => "GitHub Dark",
            ThemeId::NightOwl => "Night Owl",
            ThemeId::SynthWave84 => "SynthWave '84",
            ThemeId::AyuMirage => "Ayu Mirage",
            ThemeId::MaterialOcean => "Material Ocean",
            ThemeId::Cobalt2 => "Cobalt2",
            ThemeId::Horizon => "Horizon",
            ThemeId::Vesper => "Vesper",
            ThemeId::NordLight => "Nord Light",
            ThemeId::MidnightAurora => "Midnight Aurora",
            ThemeId::CyberpunkNeon => "Cyberpunk Neon",
            ThemeId::SunsetGlow => "Sunset Glow",
            ThemeId::Palenight => "Palenight",
            ThemeId::ShadesOfPurple => "Shades of Purple",
            ThemeId::Poimandres => "Poimandres",
            ThemeId::Oxocarbon => "Oxocarbon",
            ThemeId::OceanBreeze => "Ocean Breeze",
            ThemeId::MatchaLight => "Matcha",
            ThemeId::SakuraLight => "Sakura",
            ThemeId::LavenderFrost => "Lavender Frost",
            ThemeId::RosePineDawn => "Rose Pine Dawn",
            ThemeId::PaperMinimal => "Paper",
            ThemeId::PeachSorbet => "Peach Sorbet",
            ThemeId::MintFrost => "Mint Frost",
            ThemeId::ObsidianGold => "Obsidian Gold",
            ThemeId::EmeraldNight => "Emerald Night",
            ThemeId::CrimsonVelvet => "Crimson Velvet",
            ThemeId::DeepSpace => "Deep Space",
            ThemeId::ArcticAbyss => "Arctic Abyss",
            ThemeId::AmberDusk => "Amber Dusk",
            ThemeId::Moonlight => "Moonlight",
            ThemeId::CarbonTeal => "Carbon Teal",
            ThemeId::PlumTwilight => "Plum Twilight",
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            ThemeId::Dark => dark_palette(
                rgb(0x0B0E14), rgb(0x3B82F6), rgb(0x8B5CF6), rgb(0x06B6D4),
                rgb(0xF3F6FC), rgb(0xB4BECE), rgb(0x738098),
                rgb(0x5B9BFF), rgb(0x34D399), rgb(0xFBBF24), rgb(0xF87171), rgb(0x38BDF8),
                rgb(0xC084FC), rgb(0x86EFAC), rgb(0xFCD34D), rgb(0x64748B), rgb(0x7DD3FC), rgb(0xF472B6),
            ),
            ThemeId::Light => light_palette(
                rgb(0xF2F2F7), rgb(0x3B9EFF), rgb(0x7C7BFF), rgb(0x1AC8E8),
                rgb(0x000000), rgb(0x3C3C43), rgb(0x6E6E73),
                rgb(0x007AFF), rgb(0x28A745), rgb(0xD97706), rgb(0xFF3B30), rgb(0x0A84FF),
                rgb(0x5856D6), rgb(0x1E8E3E), rgb(0xC2410C), rgb(0x6E6E73), rgb(0x0071A4), rgb(0xAF52DE),
            ),
            ThemeId::TokyoNight => dark_palette(
                rgb(0x1A1B26), rgb(0x7AA2F7), rgb(0xBB9AF7), rgb(0x2AC3DE),
                rgb(0xC0CAF5), rgb(0x9AA5CE), rgb(0x7A85B5),
                rgb(0x7AA2F7), rgb(0x9ECE6A), rgb(0xE0AF68), rgb(0xF7768E), rgb(0x7DCFFF),
                rgb(0xBB9AF7), rgb(0x9ECE6A), rgb(0xFF9E64), rgb(0x565F89), rgb(0x2AC3DE), rgb(0x7AA2F7),
            ),
            ThemeId::CatppuccinMocha => dark_palette(
                rgb(0x1E1E2E), rgb(0x89B4FA), rgb(0xCBA6F7), rgb(0xF5C2E7),
                rgb(0xCDD6F4), rgb(0xBAC2DE), rgb(0x8B90AB),
                rgb(0x89B4FA), rgb(0xA6E3A1), rgb(0xF9E2AF), rgb(0xF38BA8), rgb(0x89DCEB),
                rgb(0xCBA6F7), rgb(0xA6E3A1), rgb(0xFAB387), rgb(0x6C7086), rgb(0x94E2D5), rgb(0x89B4FA),
            ),
            ThemeId::CatppuccinLatte => light_palette(
                rgb(0xEFF1F5), rgb(0x1E66F5), rgb(0x8839EF), rgb(0x04A5E5),
                rgb(0x34374B), rgb(0x4E5168), rgb(0x5C6178),
                rgb(0x1E66F5), rgb(0x40A02B), rgb(0xDF8E1D), rgb(0xD20F39), rgb(0x04A5E5),
                rgb(0x8839EF), rgb(0x40A02B), rgb(0xFE640B), rgb(0x8C8FA1), rgb(0x179299), rgb(0x1E66F5),
            ),
            ThemeId::Dracula => dark_palette(
                rgb(0x1E1F29), rgb(0xBD93F9), rgb(0xFF79C6), rgb(0x8BE9FD),
                rgb(0xF8F8F2), rgb(0xCDD0E0), rgb(0x6272A4),
                rgb(0xBD93F9), rgb(0x50FA7B), rgb(0xF1FA8C), rgb(0xFF5555), rgb(0x8BE9FD),
                rgb(0xFF79C6), rgb(0xF1FA8C), rgb(0xBD93F9), rgb(0x6272A4), rgb(0x8BE9FD), rgb(0x50FA7B),
            ),
            ThemeId::Nord => dark_palette(
                rgb(0x242933), rgb(0x88C0D0), rgb(0x81A1C1), rgb(0xB48EAD),
                rgb(0xECEFF4), rgb(0xD8DEE9), rgb(0x7B88A1),
                rgb(0x88C0D0), rgb(0xA3BE8C), rgb(0xEBCB8B), rgb(0xBF616A), rgb(0x81A1C1),
                rgb(0x81A1C1), rgb(0xA3BE8C), rgb(0xB48EAD), rgb(0x616E88), rgb(0x8FBCBB), rgb(0x88C0D0),
            ),
            ThemeId::GruvboxDark => dark_palette(
                rgb(0x1D2021), rgb(0xFABD2F), rgb(0xFE8019), rgb(0x8EC07C),
                rgb(0xEBDBB2), rgb(0xD5C4A1), rgb(0x928374),
                rgb(0xFABD2F), rgb(0xB8BB26), rgb(0xFE8019), rgb(0xFB4934), rgb(0x83A598),
                rgb(0xFB4934), rgb(0xB8BB26), rgb(0xD3869B), rgb(0x928374), rgb(0xFABD2F), rgb(0x8EC07C),
            ),
            ThemeId::OneDark => dark_palette(
                rgb(0x1E222A), rgb(0x61AFEF), rgb(0xC678DD), rgb(0x56B6C2),
                rgb(0xABB2BF), rgb(0x9AA2B1), rgb(0x7E8696),
                rgb(0x61AFEF), rgb(0x98C379), rgb(0xE5C07B), rgb(0xE06C75), rgb(0x56B6C2),
                rgb(0xC678DD), rgb(0x98C379), rgb(0xD19A66), rgb(0x5C6370), rgb(0xE5C07B), rgb(0x61AFEF),
            ),
            ThemeId::SolarizedDark => dark_palette(
                rgb(0x00212B), rgb(0x268BD2), rgb(0x2AA198), rgb(0x6C71C4),
                rgb(0xEEE8D5), rgb(0x93A1A1), rgb(0x657B83),
                rgb(0x268BD2), rgb(0x859900), rgb(0xB58900), rgb(0xDC322F), rgb(0x2AA198),
                rgb(0x859900), rgb(0x2AA198), rgb(0xD33682), rgb(0x586E75), rgb(0xB58900), rgb(0x268BD2),
            ),
            ThemeId::SolarizedLight => light_palette(
                rgb(0xFDF6E3), rgb(0x268BD2), rgb(0x2AA198), rgb(0xCB4B16),
                rgb(0x073642), rgb(0x3E545B), rgb(0x526468),
                rgb(0x268BD2), rgb(0x859900), rgb(0xB58900), rgb(0xDC322F), rgb(0x2AA198),
                rgb(0x859900), rgb(0x2AA198), rgb(0xD33682), rgb(0x93A1A1), rgb(0xB58900), rgb(0x268BD2),
            ),
            ThemeId::RosePine => dark_palette(
                rgb(0x191724), rgb(0xC4A7E7), rgb(0xEBBCBA), rgb(0x9CCFD8),
                rgb(0xE0DEF4), rgb(0xB4B0D0), rgb(0x6E6A86),
                rgb(0xC4A7E7), rgb(0x9CCFD8), rgb(0xF6C177), rgb(0xEB6F92), rgb(0x31748F),
                rgb(0x31748F), rgb(0xF6C177), rgb(0xEBBCBA), rgb(0x6E6A86), rgb(0x9CCFD8), rgb(0xC4A7E7),
            ),
            ThemeId::EverforestDark => dark_palette(
                rgb(0x232A2E), rgb(0xA7C080), rgb(0x7FBBB3), rgb(0xDBBC7F),
                rgb(0xD3C6AA), rgb(0xB0B8A8), rgb(0x7A8478),
                rgb(0xA7C080), rgb(0xA7C080), rgb(0xDBBC7F), rgb(0xE67E80), rgb(0x7FBBB3),
                rgb(0xE67E80), rgb(0xA7C080), rgb(0xD699B6), rgb(0x859289), rgb(0xDBBC7F), rgb(0x7FBBB3),
            ),
            ThemeId::Kanagawa => dark_palette(
                rgb(0x16161D), rgb(0x7E9CD8), rgb(0x957FB8), rgb(0x7AA89F),
                rgb(0xDCD7BA), rgb(0xB8B49A), rgb(0x727169),
                rgb(0x7E9CD8), rgb(0x98BB6C), rgb(0xE6C384), rgb(0xE82424), rgb(0x7FB4CA),
                rgb(0x957FB8), rgb(0x98BB6C), rgb(0xD27E99), rgb(0x727169), rgb(0x7AA89F), rgb(0x7E9CD8),
            ),
            ThemeId::MonokaiPro => dark_palette(
                rgb(0x1E1C1E), rgb(0xFF6188), rgb(0xAB9DF2), rgb(0x78DCE8),
                rgb(0xFCFCFA), rgb(0xC1C0C0), rgb(0x727072),
                rgb(0xFFD866), rgb(0xA9DC76), rgb(0xFC9867), rgb(0xFF6188), rgb(0x78DCE8),
                rgb(0xFF6188), rgb(0xFFD866), rgb(0xAB9DF2), rgb(0x727072), rgb(0x78DCE8), rgb(0xA9DC76),
            ),
            ThemeId::GitHubDark => dark_palette(
                rgb(0x0D1117), rgb(0x58A6FF), rgb(0xBC8CFF), rgb(0x3FB950),
                rgb(0xE6EDF3), rgb(0x9EA7B3), rgb(0x6E7681),
                rgb(0x58A6FF), rgb(0x3FB950), rgb(0xD29922), rgb(0xF85149), rgb(0x79C0FF),
                rgb(0xFF7B72), rgb(0xA5D6FF), rgb(0x79C0FF), rgb(0x8B949E), rgb(0xFFA657), rgb(0xD2A8FF),
            ),
            ThemeId::NightOwl => dark_palette(
                rgb(0x011627), rgb(0x82AAFF), rgb(0xC792EA), rgb(0x21C7A8),
                rgb(0xD6DEEB), rgb(0xA8B8CE), rgb(0x637777),
                rgb(0x82AAFF), rgb(0xADDB67), rgb(0xECC48D), rgb(0xEF5350), rgb(0x7FDBCA),
                rgb(0xC792EA), rgb(0xECC48D), rgb(0xF78C6C), rgb(0x637777), rgb(0x7FDBCA), rgb(0x82AAFF),
            ),
            ThemeId::SynthWave84 => dark_palette(
                rgb(0x262335), rgb(0xFF7EDB), rgb(0x36F9F6), rgb(0xFEDE5D),
                rgb(0xF4EEFD), rgb(0xC6B8DD), rgb(0x848BBD),
                rgb(0xFF7EDB), rgb(0x72F1B8), rgb(0xFEDE5D), rgb(0xFE4450), rgb(0x36F9F6),
                rgb(0xFEDE5D), rgb(0xFF8B39), rgb(0xF97E72), rgb(0x848BBD), rgb(0x36F9F6), rgb(0xFF7EDB),
            ),
            ThemeId::AyuMirage => dark_palette(
                rgb(0x1F2430), rgb(0xFFCC66), rgb(0x5CCFE6), rgb(0xF28779),
                rgb(0xCCCAC2), rgb(0x9EA3B0), rgb(0x686F7E),
                rgb(0xFFCC66), rgb(0xD5FF80), rgb(0xFFAD66), rgb(0xF28779), rgb(0x73D0FF),
                rgb(0xFFA759), rgb(0xD5FF80), rgb(0xDFBFFF), rgb(0x5C6773), rgb(0x5CCFE6), rgb(0xFFD173),
            ),
            ThemeId::MaterialOcean => dark_palette(
                rgb(0x0F111A), rgb(0x82AAFF), rgb(0xC792EA), rgb(0x89DDFF),
                rgb(0xDCE3F2), rgb(0x9FAAC4), rgb(0x7B86A6),
                rgb(0x82AAFF), rgb(0xC3E88D), rgb(0xFFCB6B), rgb(0xFF5370), rgb(0x89DDFF),
                rgb(0xC792EA), rgb(0xC3E88D), rgb(0xF78C6C), rgb(0x545D78), rgb(0xFFCB6B), rgb(0x82AAFF),
            ),
            ThemeId::Cobalt2 => dark_palette(
                rgb(0x193549), rgb(0xFFC600), rgb(0x0088FF), rgb(0x80FCFF),
                rgb(0xFFFFFF), rgb(0xBDD2E4), rgb(0x6D8FA8),
                rgb(0xFFC600), rgb(0x3AD900), rgb(0xFF9D00), rgb(0xFF628C), rgb(0x80FCFF),
                rgb(0xFF9D00), rgb(0x3AD900), rgb(0xFF628C), rgb(0x0088FF), rgb(0x80FCFF), rgb(0xFFC600),
            ),
            ThemeId::Horizon => dark_palette(
                rgb(0x1C1E26), rgb(0xE95678), rgb(0xFAB795), rgb(0xB877DB),
                rgb(0xE8E2E5), rgb(0xB5ABB2), rgb(0x6C6F93),
                rgb(0xE95678), rgb(0x27D796), rgb(0xFAC29A), rgb(0xF43E5C), rgb(0x25B0BC),
                rgb(0xB877DB), rgb(0xFAB795), rgb(0xF09483), rgb(0x6C6F93), rgb(0x25B0BC), rgb(0xE95678),
            ),
            ThemeId::Vesper => dark_palette(
                rgb(0x101010), rgb(0xFFC799), rgb(0x99FFE4), rgb(0x7E7E8A),
                rgb(0xF2F2F2), rgb(0xB8B8B8), rgb(0x8E8E8E),
                rgb(0xFFC799), rgb(0x99FFE4), rgb(0xFFC799), rgb(0xFF8080), rgb(0xA0B4FF),
                rgb(0xA0A0A0), rgb(0x99FFE4), rgb(0xFFC799), rgb(0x5C5C5C), rgb(0xFFC799), rgb(0xFFFFFF),
            ),
            ThemeId::NordLight => light_palette(
                rgb(0xECEFF4), rgb(0x4C79B8), rgb(0x5BA8C2), rgb(0xA6759E),
                rgb(0x2E3440), rgb(0x4C566A), rgb(0x7B88A1),
                rgb(0x5E81AC), rgb(0x5C8F55), rgb(0xB47C2C), rgb(0xBF616A), rgb(0x4C7A96),
                rgb(0x5E81AC), rgb(0x5C8F55), rgb(0x9E608E), rgb(0x8A96AB), rgb(0x4C8C8A), rgb(0x3B6EA5),
            ),
            ThemeId::MidnightAurora => dark_palette(
                rgb(0x070D1A), rgb(0x10B981), rgb(0x8B5CF6), rgb(0x06B6D4),
                rgb(0xE8F4F8), rgb(0xA4BECF), rgb(0x617D92),
                rgb(0x2DD4BF), rgb(0x34D399), rgb(0xFBBF24), rgb(0xFB7185), rgb(0x38BDF8),
                rgb(0xA78BFA), rgb(0x6EE7B7), rgb(0x67E8F9), rgb(0x5B768B), rgb(0x2DD4BF), rgb(0x60A5FA),
            ),
            ThemeId::CyberpunkNeon => dark_palette(
                rgb(0x0B0617), rgb(0xFF007F), rgb(0x00F5FF), rgb(0xFCEE0A),
                rgb(0xF8F0FF), rgb(0xC9B3E0), rgb(0x7E6799),
                rgb(0xFF2E97), rgb(0x00F5A0), rgb(0xFCEE0A), rgb(0xFF3860), rgb(0x00E5FF),
                rgb(0xFF2E97), rgb(0xFCEE0A), rgb(0x00F5FF), rgb(0x7A6394), rgb(0xB388FF), rgb(0x00F5A0),
            ),
            ThemeId::SunsetGlow => dark_palette(
                rgb(0x1B111C), rgb(0xFF6B6B), rgb(0xFFA94D), rgb(0xB197FC),
                rgb(0xFFF0EB), rgb(0xD2B5B8), rgb(0x8E6C7A),
                rgb(0xFF7A59), rgb(0x63E6BE), rgb(0xFFD43B), rgb(0xFF5C77), rgb(0x74C0FC),
                rgb(0xFF8787), rgb(0xFFD43B), rgb(0xFFA94D), rgb(0x8C6B79), rgb(0xCC9AF8), rgb(0x63E6BE),
            ),
            ThemeId::Palenight => dark_palette(
                rgb(0x1B1E2B), rgb(0x82AAFF), rgb(0xC792EA), rgb(0x89DDFF),
                rgb(0xE0E6F8), rgb(0xA6ACCD), rgb(0x676E95),
                rgb(0x82AAFF), rgb(0xC3E88D), rgb(0xFFCB6B), rgb(0xF07178), rgb(0x89DDFF),
                rgb(0xC792EA), rgb(0xC3E88D), rgb(0xF78C6C), rgb(0x676E95), rgb(0xFFCB6B), rgb(0x82AAFF),
            ),
            ThemeId::ShadesOfPurple => dark_palette(
                rgb(0x1E1A42), rgb(0x9EFFFF), rgb(0xFF9D00), rgb(0xA599E9),
                rgb(0xFFFFFF), rgb(0xC9C2F5), rgb(0x7E74B8),
                rgb(0xFAD000), rgb(0xA5FF90), rgb(0xFF9D00), rgb(0xFF628C), rgb(0x9EFFFF),
                rgb(0xFF9D00), rgb(0xA5FF90), rgb(0xFF628C), rgb(0x9A8CE0), rgb(0x9EFFFF), rgb(0xFAD000),
            ),
            ThemeId::Poimandres => dark_palette(
                rgb(0x141720), rgb(0x5DE4C7), rgb(0x89DDFF), rgb(0xADD7FF),
                rgb(0xE4F0FB), rgb(0xA6ACCD), rgb(0x68708A),
                rgb(0x5DE4C7), rgb(0x5DE4C7), rgb(0xFFFAC2), rgb(0xD0679D), rgb(0x89DDFF),
                rgb(0x91B4D5), rgb(0x5DE4C7), rgb(0xADD7FF), rgb(0x6C738F), rgb(0x89DDFF), rgb(0xFCC5E9),
            ),
            ThemeId::Oxocarbon => dark_palette(
                rgb(0x161616), rgb(0xFF7EB6), rgb(0x33B1FF), rgb(0xBE95FF),
                rgb(0xF2F4F8), rgb(0xC6C6C6), rgb(0x787878),
                rgb(0x33B1FF), rgb(0x42BE65), rgb(0xFFE97B), rgb(0xEE5396), rgb(0x82CFFF),
                rgb(0x33B1FF), rgb(0xBE95FF), rgb(0xFF7EB6), rgb(0x6F6F6F), rgb(0x3DDBD9), rgb(0x78A9FF),
            ),
            ThemeId::OceanBreeze => light_palette(
                rgb(0xEBF6FC), rgb(0x0EA5E9), rgb(0x14B8A6), rgb(0x6366F1),
                rgb(0x0B2545), rgb(0x335C7D), rgb(0x6286A3),
                rgb(0x0284C7), rgb(0x0D9488), rgb(0xD97706), rgb(0xE11D48), rgb(0x0891B2),
                rgb(0x0369A1), rgb(0x0F766E), rgb(0x4F46E5), rgb(0x64859E), rgb(0x0891B2), rgb(0x2563EB),
            ),
            ThemeId::MatchaLight => light_palette(
                rgb(0xF3F7EE), rgb(0x65A30D), rgb(0x10B981), rgb(0xF59E0B),
                rgb(0x1F2E1A), rgb(0x475E3E), rgb(0x748A6B),
                rgb(0x4D7C0F), rgb(0x15803D), rgb(0xB45309), rgb(0xBE123C), rgb(0x0F766E),
                rgb(0x3F6212), rgb(0x047857), rgb(0xB45309), rgb(0x718569), rgb(0x0F766E), rgb(0x9A3412),
            ),
            ThemeId::SakuraLight => light_palette(
                rgb(0xFDF2F6), rgb(0xEC4899), rgb(0xA855F7), rgb(0x0EA5E9),
                rgb(0x331628), rgb(0x633B53), rgb(0x966E86),
                rgb(0xDB2777), rgb(0x059669), rgb(0xC2410C), rgb(0xE11D48), rgb(0x0284C7),
                rgb(0xBE185D), rgb(0x0F766E), rgb(0x7E22CE), rgb(0x9A7A8C), rgb(0x0369A1), rgb(0xC026D3),
            ),
            ThemeId::LavenderFrost => light_palette(
                rgb(0xF3F1FC), rgb(0x8B5CF6), rgb(0x3B82F6), rgb(0x14B8A6),
                rgb(0x1E1B4B), rgb(0x474378), rgb(0x7673A3),
                rgb(0x7C3AED), rgb(0x059669), rgb(0xD97706), rgb(0xDC2626), rgb(0x2563EB),
                rgb(0x6D28D9), rgb(0x047857), rgb(0xBE185D), rgb(0x7C79A3), rgb(0x0284C7), rgb(0x4F46E5),
            ),
            ThemeId::RosePineDawn => light_palette(
                rgb(0xFAF4ED), rgb(0xD7827E), rgb(0x907AA9), rgb(0x56949F),
                rgb(0x3D3958), rgb(0x575279), rgb(0x69637A),
                rgb(0x907AA9), rgb(0x286983), rgb(0xEA9D34), rgb(0xB4637A), rgb(0x56949F),
                rgb(0x286983), rgb(0xEA9D34), rgb(0xD7827E), rgb(0x9893A5), rgb(0x56949F), rgb(0x907AA9),
            ),
            ThemeId::PaperMinimal => light_palette(
                rgb(0xF7F7F5), rgb(0x64748B), rgb(0x6366F1), rgb(0x0D9488),
                rgb(0x111827), rgb(0x374151), rgb(0x5B6472),
                rgb(0x334155), rgb(0x15803D), rgb(0xB45309), rgb(0xB91C1C), rgb(0x0369A1),
                rgb(0x4338CA), rgb(0x15803D), rgb(0xC2410C), rgb(0x6B7280), rgb(0x0F766E), rgb(0x1D4ED8),
            ),
            ThemeId::PeachSorbet => light_palette(
                rgb(0xFFF4EC), rgb(0xFB923C), rgb(0xF472B6), rgb(0xFBBF24),
                rgb(0x3B1E14), rgb(0x63392A), rgb(0x825545),
                rgb(0xEA580C), rgb(0x059669), rgb(0xB45309), rgb(0xDC2626), rgb(0x0284C7),
                rgb(0xC2410C), rgb(0x0F766E), rgb(0xBE185D), rgb(0x8C6254), rgb(0x9A3412), rgb(0xB91C1C),
            ),
            ThemeId::MintFrost => light_palette(
                rgb(0xEFFBF6), rgb(0x10B981), rgb(0x14B8A6), rgb(0x38BDF8),
                rgb(0x0F2922), rgb(0x2F5247), rgb(0x527368),
                rgb(0x059669), rgb(0x15803D), rgb(0xB45309), rgb(0xDC2626), rgb(0x0284C7),
                rgb(0x047857), rgb(0x0F766E), rgb(0x0369A1), rgb(0x5B7B70), rgb(0x0D9488), rgb(0x2563EB),
            ),
            ThemeId::ObsidianGold => dark_palette(
                rgb(0x0B0B0F), rgb(0xD4AF37), rgb(0xF59E0B), rgb(0x92400E),
                rgb(0xFBF6E9), rgb(0xD6CAA9), rgb(0x9E9172),
                rgb(0xEAB308), rgb(0x34D399), rgb(0xFBBF24), rgb(0xF87171), rgb(0x38BDF8),
                rgb(0xFCD34D), rgb(0x86EFAC), rgb(0xFDBA74), rgb(0x7F755C), rgb(0xE5C158), rgb(0xFDE68A),
            ),
            ThemeId::EmeraldNight => dark_palette(
                rgb(0x071411), rgb(0x10B981), rgb(0x14B8A6), rgb(0x34D399),
                rgb(0xE6FBF3), rgb(0xA6D1C0), rgb(0x6FA18F),
                rgb(0x10B981), rgb(0x34D399), rgb(0xFBBF24), rgb(0xFB7185), rgb(0x2DD4BF),
                rgb(0x34D399), rgb(0x6EE7B7), rgb(0xFDE047), rgb(0x5A8475), rgb(0x2DD4BF), rgb(0xA7F3D0),
            ),
            ThemeId::CrimsonVelvet => dark_palette(
                rgb(0x140A0E), rgb(0xE11D48), rgb(0xFB7185), rgb(0xA855F7),
                rgb(0xFCEEF2), rgb(0xD4B1BC), rgb(0xA07885),
                rgb(0xF43F5E), rgb(0x34D399), rgb(0xFBBF24), rgb(0xFB7185), rgb(0x60A5FA),
                rgb(0xFB7185), rgb(0xFDE047), rgb(0xC084FC), rgb(0x84606C), rgb(0xF472B6), rgb(0xFDA4AF),
            ),
            ThemeId::DeepSpace => dark_palette(
                rgb(0x050712), rgb(0x4F46E5), rgb(0x7C3AED), rgb(0x06B6D4),
                rgb(0xEDF2FF), rgb(0xA9B6DB), rgb(0x7886B0),
                rgb(0x6366F1), rgb(0x34D399), rgb(0xFBBF24), rgb(0xF87171), rgb(0x22D3EE),
                rgb(0x818CF8), rgb(0x67E8F9), rgb(0xC084FC), rgb(0x606E96), rgb(0x38BDF8), rgb(0xA5B4FC),
            ),
            ThemeId::ArcticAbyss => dark_palette(
                rgb(0x06101A), rgb(0x0EA5E9), rgb(0x22D3EE), rgb(0x3B82F6),
                rgb(0xE8F6FF), rgb(0xA5C8DE), rgb(0x6F96B0),
                rgb(0x38BDF8), rgb(0x2DD4BF), rgb(0xFBBF24), rgb(0xFB7185), rgb(0x7DD3FC),
                rgb(0x38BDF8), rgb(0x67E8F9), rgb(0x93C5FD), rgb(0x577A94), rgb(0x22D3EE), rgb(0xBAE6FD),
            ),
            ThemeId::AmberDusk => dark_palette(
                rgb(0x140F0A), rgb(0xF59E0B), rgb(0xEA580C), rgb(0xFBBF24),
                rgb(0xFFF5E6), rgb(0xD9C0A3), rgb(0xA68A6A),
                rgb(0xF59E0B), rgb(0x84CC16), rgb(0xFBBF24), rgb(0xF87171), rgb(0x38BDF8),
                rgb(0xFDBA74), rgb(0xFDE047), rgb(0xFB923C), rgb(0x876E53), rgb(0xFCD34D), rgb(0xFEF08A),
            ),
            ThemeId::Moonlight => dark_palette(
                rgb(0x111524), rgb(0x818CF8), rgb(0x93C5FD), rgb(0xC4B5FD),
                rgb(0xEEF2FF), rgb(0xB4BFE0), rgb(0x8290BA),
                rgb(0x93C5FD), rgb(0x6EE7B7), rgb(0xFDE68A), rgb(0xFDA4AF), rgb(0x7DD3FC),
                rgb(0xC4B5FD), rgb(0x99F6E4), rgb(0x93C5FD), rgb(0x68769E), rgb(0xA5B4FC), rgb(0xDDD6FE),
            ),
            ThemeId::CarbonTeal => dark_palette(
                rgb(0x0E1214), rgb(0x14B8A6), rgb(0x06B6D4), rgb(0x2DD4BF),
                rgb(0xE8F4F5), rgb(0xA3C0C4), rgb(0x739296),
                rgb(0x2DD4BF), rgb(0x34D399), rgb(0xFBBF24), rgb(0xFB7185), rgb(0x22D3EE),
                rgb(0x2DD4BF), rgb(0x5EEAD4), rgb(0x67E8F9), rgb(0x5B7A7E), rgb(0x38BDF8), rgb(0x99F6E4),
            ),
            ThemeId::PlumTwilight => dark_palette(
                rgb(0x150E1F), rgb(0xC084FC), rgb(0xE879F9), rgb(0xF472B6),
                rgb(0xF5EEFF), rgb(0xC9B3E6), rgb(0x967EB8),
                rgb(0xC084FC), rgb(0x6EE7B7), rgb(0xFCD34D), rgb(0xFB7185), rgb(0x7DD3FC),
                rgb(0xE879F9), rgb(0xF9A8D4), rgb(0xC4B5FD), rgb(0x7A639B), rgb(0xF472B6), rgb(0xD8B4FE),
            ),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub style: crate::style::StyleTokens,
    pub is_light: bool,
    pub bg_base: Color32,
    pub mesh_a: Color32,
    pub mesh_b: Color32,
    pub mesh_c: Color32,
    pub glass_fill: Color32,
    pub glass_fill_strong: Color32,
    pub glass_fill_hover: Color32,
    pub glass_border: Color32,
    pub glass_rim_top: Color32,
    pub glass_rim_inner: Color32,
    pub glass_shadow: Color32,
    pub modal_scrim: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub info: Color32,
    pub sql_kw: Color32,
    pub sql_str: Color32,
    pub sql_num: Color32,
    pub sql_comment: Color32,
    pub sql_type: Color32,
    pub sql_func: Color32,
    pub row_odd: Color32,
    pub input_bg: Color32,
    pub divider: Color32,
}

#[allow(clippy::too_many_arguments)]
fn dark_palette(
    bg_base: Color32,
    mesh_a: Color32,
    mesh_b: Color32,
    mesh_c: Color32,
    text_primary: Color32,
    text_secondary: Color32,
    text_muted: Color32,
    accent: Color32,
    success: Color32,
    warning: Color32,
    danger: Color32,
    info: Color32,
    sql_kw: Color32,
    sql_str: Color32,
    sql_num: Color32,
    sql_comment: Color32,
    sql_type: Color32,
    sql_func: Color32,
) -> Palette {
    Palette {
        style: crate::style::StyleTokens::STANDARD,
        is_light: false,
        bg_base,
        mesh_a,
        mesh_b,
        mesh_c,
        glass_fill: Color32::from_rgba_unmultiplied(240, 246, 255, 11),
        glass_fill_strong: Color32::from_rgba_unmultiplied(10, 13, 20, 212),
        glass_fill_hover: Color32::from_rgba_unmultiplied(240, 246, 255, 24),
        glass_border: Color32::from_rgba_unmultiplied(255, 255, 255, 44),
        glass_rim_top: Color32::from_rgba_unmultiplied(245, 250, 255, 92),
        glass_rim_inner: Color32::from_rgba_unmultiplied(238, 246, 255, 42),
        glass_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 156),
        modal_scrim: Color32::from_rgba_unmultiplied(3, 6, 12, 174),
        text_primary,
        text_secondary,
        text_muted,
        accent,
        accent_soft: with_alpha(accent, 48),
        success,
        warning,
        danger,
        info,
        sql_kw,
        sql_str,
        sql_num,
        sql_comment,
        sql_type,
        sql_func,
        row_odd: Color32::from_rgba_unmultiplied(255, 255, 255, 8),
        input_bg: Color32::from_rgba_unmultiplied(6, 8, 14, 96),
        divider: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
    }
}

#[allow(clippy::too_many_arguments)]
fn light_palette(
    bg_base: Color32,
    mesh_a: Color32,
    mesh_b: Color32,
    mesh_c: Color32,
    text_primary: Color32,
    text_secondary: Color32,
    text_muted: Color32,
    accent: Color32,
    success: Color32,
    warning: Color32,
    danger: Color32,
    info: Color32,
    sql_kw: Color32,
    sql_str: Color32,
    sql_num: Color32,
    sql_comment: Color32,
    sql_type: Color32,
    sql_func: Color32,
) -> Palette {
    Palette {
        style: crate::style::StyleTokens::STANDARD,
        is_light: true,
        bg_base,
        mesh_a,
        mesh_b,
        mesh_c,
        glass_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 62),
        glass_fill_strong: Color32::from_rgba_unmultiplied(252, 254, 255, 212),
        glass_fill_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 128),
        glass_border: Color32::from_rgba_unmultiplied(15, 23, 42, 38),
        glass_rim_top: Color32::from_rgba_unmultiplied(255, 255, 255, 250),
        glass_rim_inner: Color32::from_rgba_unmultiplied(255, 255, 255, 188),
        glass_shadow: Color32::from_rgba_unmultiplied(15, 23, 42, 48),
        modal_scrim: Color32::from_rgba_unmultiplied(15, 23, 42, 88),
        text_primary,
        text_secondary,
        text_muted,
        accent,
        accent_soft: with_alpha(accent, 36),
        success,
        warning,
        danger,
        info,
        sql_kw,
        sql_str,
        sql_num,
        sql_comment,
        sql_type,
        sql_func,
        row_odd: Color32::from_rgba_unmultiplied(15, 23, 42, 6),
        input_bg: Color32::from_rgba_unmultiplied(228, 230, 238, 178),
        divider: Color32::from_rgba_unmultiplied(15, 23, 42, 18),
    }
}

pub const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Returns crisp dark or white text color depending on the background's relative luminance.
pub fn contrast_text(bg: Color32) -> Color32 {
    if crate::style::contrast(bg, Color32::WHITE) >= 4.5 {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

pub fn apply_egui_theme(ctx: &egui::Context, p: &Palette) {
    let mut visuals = if p.is_light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = p.glass_fill_strong;
    visuals.window_stroke = Stroke::new(1.0, p.glass_border);
    visuals.window_corner_radius = CornerRadius::same(p.style.panel_radius);
    visuals.menu_corner_radius = CornerRadius::same(p.style.menu_radius);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 22,
        spread: 0,
        color: with_alpha(p.glass_shadow, if p.is_light { 36 } else { 115 }),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: with_alpha(p.glass_shadow, if p.is_light { 32 } else { 105 }),
    };
    if p.liquid() {
        visuals.window_shadow = p.shadow(12, 28);
        visuals.popup_shadow = p.shadow(7, 18);
    }
    visuals.extreme_bg_color = p.input_bg;
    visuals.faint_bg_color = p.row_odd;
    visuals.override_text_color = Some(p.text_primary);
    visuals.hyperlink_color = p.accent;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, p.accent);

    visuals.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.divider);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(p.style.note_radius);

    visuals.widgets.inactive.bg_fill = p.glass_fill;
    visuals.widgets.inactive.weak_bg_fill = p.glass_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.glass_border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(p.style.control_radius);

    visuals.widgets.hovered.bg_fill = p.glass_fill_hover;
    visuals.widgets.hovered.weak_bg_fill = p.glass_fill_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.glass_rim_top);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(p.style.control_radius);

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(p.style.control_radius);

    visuals.widgets.open.bg_fill = p.glass_fill_hover;
    visuals.widgets.open.weak_bg_fill = p.glass_fill_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, p.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(p.style.control_radius);

    ctx.set_theme(if p.is_light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });
    ctx.set_visuals(visuals);

    let mut style = (*ctx.global_style()).clone();
    style.animation_time = p.style.hover_time;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.5);
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.combo_height = 280.0;
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    ctx.set_global_style(style);
}
