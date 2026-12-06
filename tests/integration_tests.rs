use assert_cmd::Command;
use predicates::prelude::*;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct TestCase<'a> {
    pub envs: Option<&'a HashMap<&'a str, &'a str>>,
    pub args: Vec<&'a str>,
    pub stdin: &'a str,
    pub stdout: &'a str,
    pub code: Option<i32>,
}

impl<'a> TestCase<'a> {
    pub fn run(self) {
        let mut cmd = Command::cargo_bin("bash-pinyin-completion-rs")
            .unwrap_or_else(|_| panic!("Failed to create command for test"));

        cmd.env_remove("PINYIN_COMP_MODE");

        for (key, value) in self.envs.unwrap_or(&HashMap::new()) {
            cmd.env(key, value);
        }

        for arg in &self.args {
            cmd.arg(arg);
        }

        if !self.stdin.is_empty() {
            cmd.write_stdin(self.stdin);
        }

        let mut assertion = cmd.assert();

        if let Some(exit_code) = self.code {
            assertion = assertion.code(exit_code);
        } else {
            assertion = assertion.success();
        }

        assertion.stdout(predicate::eq(self.stdout));
    }
}

impl<'a> Default for TestCase<'a> {
    fn default() -> Self {
        TestCase {
            envs: None,
            args: Vec::new(),
            stdin: "",
            stdout: "",
            code: None,
        }
    }
}

#[test]
fn test_no_arguments() {
    TestCase {
        args: vec![],
        code: Some(1),
        ..Default::default()
    }
    .run();
}

#[test]
fn test_basic_pinyin_matching() {
    TestCase {
        args: vec!["ni"],
        stdin: "你好\n世界\n拼音\n测试\n",
        stdout: "你好\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_pinyin_matching_with_multiple_candidates() {
    TestCase {
        args: vec!["shangh"],
        stdin: "上海\n深圳\n沈阳\n数据\n",
        stdout: "上海\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_mixed() {
    TestCase {
        args: vec!["ce"],
        stdin: "测试\nhello\n世界\nworld\n测量\n",
        stdout: "测试\n测量\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_prefix() {
    TestCase {
        args: vec!["py"],
        stdin: "拼音\n苹果\n朋友\n普通话\n",
        stdout: "拼音\n朋友\n",
        ..Default::default()
    }
    .run();

    TestCase {
        args: vec!["zhongg"],
        stdin: "中国\n知识\n质量\n重要\n",
        stdout: "中国\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_environment_variable_quanpin_mode() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Quanpin");

    TestCase {
        envs: Some(&env_vars),
        args: vec!["zhongguo"],
        stdin: "中国\n中心\n",
        stdout: "中国\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["zg"],
        stdin: "中国\n中心\n",
        stdout: "中国\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_environment_variable_shuangpin_mode() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "ShuangpinXiaohe");

    TestCase {
        envs: Some(&env_vars),
        args: vec!["dl"],
        stdin: "中国\n大家\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["dajx"],
        stdin: "中国\n大家\n",
        stdout: "大家\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_environment_variable_mix_mode() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Quanpin,ShuangpinXiaohe");

    TestCase {
        envs: Some(&env_vars),
        args: vec!["zhongguo"],
        stdin: "中国\n中心\n",
        stdout: "中国\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["zg"],
        stdin: "中国\n中心\n",
        stdout: "",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["vsxb"],
        stdin: "中国\n中心\n",
        stdout: "中心\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_environment_variable_multiple_shuangpin_mode() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Quanpin,ShuangpinZrm,ShuangpinXiaohe");

    TestCase {
        envs: Some(&env_vars),
        args: vec!["udpn"],
        stdin: "双拼\n用户\n",
        stdout: "双拼\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["ulpb"],
        stdin: "双拼\n用户\n",
        stdout: "",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_environment_variable_invalid_mode() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Invalid");

    TestCase {
        envs: Some(&env_vars),
        args: vec!["shuangpin"],
        stdin: "双拼\n用户\n",
        stdout: "双拼\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["yh"],
        stdin: "双拼\n用户\n",
        stdout: "用户\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_whitespace_handling() {
    TestCase {
        args: vec!["ni"],
        stdin: "你好 世界\n  中国  \n你好\n",
        stdout: "你好 世界\n你好\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_romaji_mode() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Romaji");

    // Test basic romaji matching for hiragana
    TestCase {
        envs: Some(&env_vars),
        args: vec!["ohayo"],
        stdin: "おはよう\nこんにちは\nさようなら\n",
        stdout: "おはよう\n",
        ..Default::default()
    }
    .run();

    // Test romaji matching for katakana
    TestCase {
        envs: Some(&env_vars),
        args: vec!["jojo"],
        stdin: "ジョジョ\nナルト\nワンピース\n",
        stdout: "ジョジョ\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_romaji_with_pinyin_mode() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Quanpin,Romaji");

    // Test pinyin matching still works
    TestCase {
        envs: Some(&env_vars),
        args: vec!["zhongguo"],
        stdin: "中国\n日本\n",
        stdout: "中国\n",
        ..Default::default()
    }
    .run();

    // Test romaji matching
    TestCase {
        envs: Some(&env_vars),
        args: vec!["nihon"],
        stdin: "中国\n日本\n",
        stdout: "日本\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_romaji_with_pinyin_mode_order_sensitive() {
    use std::collections::HashMap;

    let mut zrm_first = HashMap::new();
    zrm_first.insert(
        "PINYIN_COMP_MODE",
        "Romaji,Quanpin,ShuangpinZrm,ShuangpinXiaohe",
    );

    // ShuangpinZrm comes first, so Zrm code should match.
    TestCase {
        envs: Some(&zrm_first),
        args: vec!["udpn"],
        stdin: "双拼\n日本\n",
        stdout: "双拼\n",
        ..Default::default()
    }
    .run();

    // Xiaohe code should not match when Zrm is selected.
    TestCase {
        envs: Some(&zrm_first),
        args: vec!["ulpb"],
        stdin: "双拼\n日本\n",
        stdout: "",
        ..Default::default()
    }
    .run();

    // Romaji matching still works in mixed mode.
    TestCase {
        envs: Some(&zrm_first),
        args: vec!["nihon"],
        stdin: "双拼\n日本\n",
        stdout: "日本\n",
        ..Default::default()
    }
    .run();

    let mut xiaohe_first = HashMap::new();
    xiaohe_first.insert(
        "PINYIN_COMP_MODE",
        "Romaji,Quanpin,ShuangpinXiaohe,ShuangpinZrm",
    );

    // Reversing mode order switches the active shuangpin scheme.
    TestCase {
        envs: Some(&xiaohe_first),
        args: vec!["udpn"],
        stdin: "双拼\n日本\n",
        stdout: "",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&xiaohe_first),
        args: vec!["ulpb"],
        stdin: "双拼\n日本\n",
        stdout: "双拼\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&xiaohe_first),
        args: vec!["nihon"],
        stdin: "双拼\n日本\n",
        stdout: "日本\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_romaji_partial_match() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Romaji");

    // Test romaji prefix matching (starts_with is already enabled)
    // "konosubarashiisekaini" matches "この素晴らしい世界に" as a prefix
    TestCase {
        envs: Some(&env_vars),
        args: vec!["kono"],
        stdin: "この素晴らしい世界に祝福を\nあの花\n",
        stdout: "この素晴らしい世界に祝福を\n",
        ..Default::default()
    }
    .run();

    // Test another prefix matching
    TestCase {
        envs: Some(&env_vars),
        args: vec!["ano"],
        stdin: "この素晴らしい世界に祝福を\nあの花\n",
        stdout: "あの花\n",
        ..Default::default()
    }
    .run();
}

// Full mode is now the only romaji mode (Romaji alias).
#[test]
fn test_romaji_full_word_support() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Romaji");

    // Test word matching: 今日 (kyou) - available in the single Romaji mode
    TestCase {
        envs: Some(&env_vars),
        args: vec!["kyou"],
        stdin: "今日\n明日\n昨日\n",
        stdout: "今日\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_romaji_only_does_not_enable_pinyin() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Romaji");

    TestCase {
        envs: Some(&env_vars),
        args: vec!["nihao"],
        stdin: "你好\nにはお\n",
        stdout: "にはお\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["zg"],
        stdin: "中国\n音楽\n",
        stdout: "",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_romaji_noma_and_ime_variants() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Romaji");

    // Full word and noma (々) matching
    TestCase {
        envs: Some(&env_vars),
        args: vec!["ongaku"],
        stdin: "音楽\n文書\n",
        stdout: "音楽\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["bunsho"],
        stdin: "音楽\n文書\n",
        stdout: "文書\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["mizukinana"],
        stdin: "水樹奈々 - 七色ジェネレータ\n音楽\n",
        stdout: "水樹奈々 - 七色ジェネレータ\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["shikanokonokonokokoshitantan"],
        stdin: "鹿乃子のこのこ虎視眈々\n音楽\n",
        stdout: "鹿乃子のこのこ虎視眈々\n",
        ..Default::default()
    }
    .run();

    // Hepburn IME variants (tch/cch and n'/nn before vowel/y)
    for query in ["shuuseipatchi", "shuuseipacchi"] {
        TestCase {
            envs: Some(&env_vars),
            args: vec![query],
            stdin: "修正パッチ\n音楽\n",
            stdout: "修正パッチ\n",
            ..Default::default()
        }
        .run();
    }

    for query in ["kyan'isekainyonyo", "kyannisekainyonyo"] {
        TestCase {
            envs: Some(&env_vars),
            args: vec![query],
            stdin: "キャンヰ世界ニョニョ\n音楽\n",
            stdout: "キャンヰ世界ニョニョ\n",
            ..Default::default()
        }
        .run();
    }
}

#[test]
fn test_romaji_partial_kana_match() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Romaji");

    TestCase {
        envs: Some(&env_vars),
        args: vec!["ohay"],
        stdin: "おはよう\nこんにちは\n",
        stdout: "おはよう\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["ongak"],
        stdin: "音楽\n文書\n",
        stdout: "音楽\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["mizukin"],
        stdin: "水樹奈々 - 七色ジェネレータ\n音楽\n",
        stdout: "水樹奈々 - 七色ジェネレータ\n",
        ..Default::default()
    }
    .run();
}

#[test]
fn test_romaji_pinyin_ambiguous_nihao_order_independent() {
    use std::collections::HashMap;

    for mode in ["Quanpin,Romaji", "Romaji,Quanpin"] {
        let mut env_vars = HashMap::new();
        env_vars.insert("PINYIN_COMP_MODE", mode);

        TestCase {
            envs: Some(&env_vars),
            args: vec!["nihao"],
            stdin: "你好\nにはお\n",
            stdout: "你好\nにはお\n",
            ..Default::default()
        }
        .run();
    }
}

#[test]
fn test_romaji_cjk_shared_kanji_mode_boundary() {
    use std::collections::HashMap;

    let mut romaji_only = HashMap::new();
    romaji_only.insert("PINYIN_COMP_MODE", "Romaji");

    // In Romaji-only mode, Chinese pinyin ("riben") must not match "日本", while "nihon" does.
    TestCase {
        envs: Some(&romaji_only),
        args: vec!["riben"],
        stdin: "日本\n音楽\n",
        stdout: "",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&romaji_only),
        args: vec!["nihon"],
        stdin: "日本\n音楽\n",
        stdout: "日本\n",
        ..Default::default()
    }
    .run();

    let mut mixed = HashMap::new();
    mixed.insert("PINYIN_COMP_MODE", "Quanpin,Romaji");

    // In mixed mode, both Chinese pinyin and Japanese romaji match shared CJK kanji.
    for query in ["riben", "nihon"] {
        TestCase {
            envs: Some(&mixed),
            args: vec![query],
            stdin: "日本\n音楽\n",
            stdout: "日本\n",
            ..Default::default()
        }
        .run();
    }
}

#[test]
fn test_romaji_long_vowel_sokuon_and_halfwidth_katakana() {
    use std::collections::HashMap;
    let mut env_vars = HashMap::new();
    env_vars.insert("PINYIN_COMP_MODE", "Romaji");

    // Long vowel mark (ー) and middle dot (・) in katakana title
    for query in ["guran", "gurantsu"] {
        TestCase {
            envs: Some(&env_vars),
            args: vec![query],
            stdin: "グランツーリスモ オリジナル・ゲームサウンドトラック\n音楽\n",
            stdout: "グランツーリスモ オリジナル・ゲームサウンドトラック\n",
            ..Default::default()
        }
        .run();
    }

    // Sokuon (っ)
    TestCase {
        envs: Some(&env_vars),
        args: vec!["kitte"],
        stdin: "きって\nきて\n",
        stdout: "きって\n",
        ..Default::default()
    }
    .run();

    // Half-width katakana (ﾃｽﾄ / ｷｬﾝ)
    TestCase {
        envs: Some(&env_vars),
        args: vec!["tesuto"],
        stdin: "ﾃｽﾄ\n音楽\n",
        stdout: "ﾃｽﾄ\n",
        ..Default::default()
    }
    .run();

    TestCase {
        envs: Some(&env_vars),
        args: vec!["kyan"],
        stdin: "ｷｬﾝ\n音楽\n",
        stdout: "ｷｬﾝ\n",
        ..Default::default()
    }
    .run();
}
