use bknshot_domain::Icon;
use egui_phosphor::fill as f;

/// Glifo de Phosphor (variante rellena) de cada pegatina.
pub fn glyph(icon: Icon) -> &'static str {
    match icon {
        Icon::Check => f::CHECK_CIRCLE,
        Icon::Cross => f::X_CIRCLE,
        Icon::Warning => f::WARNING,
        Icon::Info => f::INFO,
        Icon::Question => f::QUESTION,
        Icon::Star => f::STAR,
        Icon::Heart => f::HEART,
        Icon::ThumbsUp => f::THUMBS_UP,
        Icon::ThumbsDown => f::THUMBS_DOWN,
        Icon::Fire => f::FIRE,
        Icon::Lightning => f::LIGHTNING,
        Icon::Bug => f::BUG,
        Icon::Cursor => f::CURSOR,
        Icon::Hand => f::HAND_POINTING,
        Icon::Eye => f::EYE,
        Icon::Lock => f::LOCK,
        Icon::Key => f::KEY,
        Icon::Pin => f::PUSH_PIN,
        Icon::Flag => f::FLAG,
        Icon::Target => f::TARGET,
        Icon::Bulb => f::LIGHTBULB,
        Icon::Rocket => f::ROCKET_LAUNCH,
        Icon::Trophy => f::TROPHY,
        Icon::Crown => f::CROWN,
        Icon::Smile => f::SMILEY,
        Icon::Sad => f::SMILEY_SAD,
        Icon::Clock => f::CLOCK,
        Icon::Bell => f::BELL,
        Icon::Chat => f::CHAT_CIRCLE_TEXT,
        Icon::Search => f::MAGNIFYING_GLASS,
        Icon::Gear => f::GEAR,
        Icon::Code => f::CODE,
        Icon::User => f::USER,
        Icon::Trash => f::TRASH,
        Icon::Link => f::LINK,
        Icon::Sparkle => f::SPARKLE,
    }
}
