//! 一枚1ファイルのカード定義を自動収集してレジストリに登録する.
//! `verified_per_card_cards` は `registry::build_default_registry` の
//! `independent_cards` から全プレイ人数 (2-4) に登録される.

mod a010_wooden_shed;
mod a034;
mod a036;
mod a053_claypipe;
mod a056_basket;
mod a058_asparagus_knife;
mod a059;
mod a060;
mod a064;
mod a081_interim_storage;
mod a092;
mod b014;
mod b018_grassland_harrow;
mod b025;
mod b029;
mod b031;
mod b044;
mod b046;
mod b069;
mod b074;
mod b075;
mod b084;
mod b119;
mod b138;
mod b166;
mod b168;
mod d009;
mod d010;
mod d016;
mod d023;
mod d027;
mod d028;
mod d031;
mod d036;
mod d045;
mod d048;
mod d050;
mod d067;
mod d069;
mod d074;
mod d096;
mod d097;
mod d114;
mod d119;
mod d122;
mod d139;
mod d153;
mod d156;
mod d166;
mod a082;
mod a102;
mod a122;
mod a131;
mod a159;

pub use a010_wooden_shed::a010_wooden_shed;
pub use a034::a034_pruning_shears;
pub use a036::a036_facades_carving;
pub use a053_claypipe::a053_claypipe;
pub use a056_basket::a056_basket;
pub use a058_asparagus_knife::a058_asparagus_knife;
pub use a059::a059_potato_ridger;
pub use a060::a060_oriental_fireplace;
pub use a064::a064_barley_mill;
pub use a081_interim_storage::a081_interim_storage;
pub use a092::a092_adoptive_parents;
pub use a082::a082;
pub use a102::a102;
pub use a122::a122;
pub use a131::a131_craft_teacher;
pub use a159::a159_joiner_of_the_sea;
pub use b014::b014_hawktower;
pub use b018_grassland_harrow::b018_grassland_harrow;
pub use b025::b025_bread_paddle;
pub use b029::b029_cookery_lesson;
pub use b031::b031_pottery_yard;
pub use b044::b044_chick_stable;
pub use b046::b046_club_house;
pub use b069::b069_potters_market;
pub use b074::b074;
pub use b075::b075;
pub use b084::b084_acorns_basket;
pub use b119::b119_lumberjack;
pub use b138::b138_forest_guardian;
pub use b166::b166_female_cowherd;
pub use b168::b168_pasture_master;
pub use d009::d009_game_trade;
pub use d010::d010_storks_nest;
pub use d016::d016_wooden_whey_bucket;
pub use d023::d023_pioneering_spirit;
pub use d027::d027_retraining;
pub use d028::d028_writing_desk;
pub use d031::d031_storeroom;
pub use d036::d036_breed_registry;
pub use d045::d045_sheep_well;
pub use d048::d048_civic_facade;
pub use d050::d050_foreign_aid;
pub use d067::d067_reap_hook;
pub use d069::d069_small_greenhouse;
pub use d074::d074_royal_wood;
pub use d096::d096_furnisher;
pub use d097::d097_begging_student;
pub use d114::d114_seed_trader;
pub use d119::d119_wood_barterer;
pub use d122::d122_clay_carrier;
pub use d139::d139_chairman;
pub use d156::d156_retail_dealer;
pub use d153::d153_wealthy_man;
pub use d166::d166_stable_milker;

pub use super::{
    CardDefinition, CardEffect, CardKind, CardRequirement, ExchangeResource, PassiveRule,
    PostPlayDestination, RoundSpacePlacementTrigger, RoundSpaceSchedule, ScoreBonusRule,
};

/// 全 per_card カード定義を収集。`registry::build_default_registry`
/// から `independent_cards` 経由で全プレイ人数 (2-4) に登録される,
/// band ファイルを触らずに新カードを追加できる.
pub fn verified_per_card_cards() -> Vec<CardDefinition> {
    vec![
        a010_wooden_shed(),
        a034_pruning_shears(),
        a036_facades_carving(),
        a053_claypipe(),
        a056_basket(),
        a058_asparagus_knife(),
        a059_potato_ridger(),
        a060_oriental_fireplace(),
        a064_barley_mill(),
        a081_interim_storage(),
        a092_adoptive_parents(),
        a082(),
        a102(),
        a122(),
        a131_craft_teacher(),
        a159_joiner_of_the_sea(),
        b014_hawktower(),
        b018_grassland_harrow(),
        b025_bread_paddle(),
        b029_cookery_lesson(),
        b031_pottery_yard(),
        b044_chick_stable(),
        b046_club_house(),
        b069_potters_market(),
        b074(),
        b075(),
        b084_acorns_basket(),
        b119_lumberjack(),
        b138_forest_guardian(),
        b166_female_cowherd(),
        b168_pasture_master(),
        d009_game_trade(),
        d010_storks_nest(),
        d016_wooden_whey_bucket(),
        d023_pioneering_spirit(),
        d027_retraining(),
        d028_writing_desk(),
        d031_storeroom(),
        d036_breed_registry(),
        d045_sheep_well(),
        d048_civic_facade(),
        d050_foreign_aid(),
        d067_reap_hook(),
        d069_small_greenhouse(),
        d074_royal_wood(),
        d096_furnisher(),
        d097_begging_student(),
        d114_seed_trader(),
        d119_wood_barterer(),
        d122_clay_carrier(),
        d139_chairman(),
        d156_retail_dealer(),
                d153_wealthy_man(),
        d166_stable_milker(),
    ]
}
