# PBI: doctorレポートの日英対応 (利用者起点・包摂性)

## ユーザーストーリー
日本語で使う利用者として、doctorレポートの見出し・説明を日本語でも読みたい、なぜならAIを使いこなす人だけでなく必要なサービスから排除されないことが重要だから

## 優先度

- 順位: 01 / 2026-12-08 起点の新規（AI-Ready・包摂性ラウンド）
- RICE スコア: 1.1（Reach=2 / Impact=2 / Confidence=80% / Effort=3）
- 根拠: 日本語利用者は全利用者の大きな部分（Reach=2）。英語で使える利用者も多く利用不能ではないため Impact=2 に留める。文言カタログ＋フォールバック方式は PBI-15 の辞書対称実績があり Confidence=80%。表示層への寄せ集めで Effort=3（ファイル記載の 3pt を採用）。順位の決定過程は `.superpowers/sdd/whywhy-30x3-12-08-rice-2026-12-09.md` のシート A・横断 R1/R2
- 依存: なし（新規 PBI への依存なし。`AdvisorLanguage`/`parse_language`・config 解決順は既存コードで充足。GUI i18n とは重複させない）

## ビジネス価値
- 原則4 (利用者起点・包摂性): `language=ja`がoptimize文面にしか効かない現状gapの解消
- 初心者・非英語話者のdoctor離脱率低下
- 測定方法: `language=ja` (config/flag/locale) 時にdoctor見出し・説明が日本語で出ること、英語出力が既存通り保たれること

## BDD受け入れシナリオ

```gherkin
Scenario: 日本語設定でdoctorが日本語になる
  Given language=jaが解決されている (flag > config > locale > 既定enの解決順)
  When 利用者がdoctorを実行する
  Then 見出し・説明文が日本語で表示される
  And 数値・scope・JSONキー等の機械可読部分は変わらない

Scenario: 英語既定は壊れない
  Given 言語設定がない
  When 利用者がdoctorを実行する
  Then 従来通りの英語表示になる
  And --format jsonのキーは言語で変わらない
```

## 受け入れ基準
- [x] 言語解決順 (`--language` > config `language` > locale > en) がdoctorにも適用される（`tests/doctor_language.rs`＋`session_env.rs`解決順テスト）
- [x] ja時に見出し・説明・提案文が日本語化される (数値・キー・scope名は不変)（`--language ja`表示テスト＋`DoctorText`単体テスト）
- [x] `--format markdown/json`でも契約破壊なし (jsonキーは言語非依存)（json日英バイト同一＋markdown拒否の日英同一テスト。語彙は`table | json`）
- [x] `NO_COLOR`/pipe時の既存振る舞いを維持（両言語でANSI混入なしテスト。`Style`ゲートは言語入力を持たない）
- [x] GUIのen/ja切替と文言の発生源が二重管理にならない（CLI側`DoctorText`カタログ、GUI辞書と非共有をコード・specで明記。GUI資産不変）

## テスト戦略（t_wadaスタイル）

### E2Eテスト
- `language=ja`解決時のdoctor表示スナップショット (合成データのみ)
- 既定en時の回帰スナップショット

### 統合テスト
- 言語解決 (flag/config/locale) のコントラクトテスト
- `--format markdown/json`でのキー不変テスト

### 単体テスト
- 文言カタログ参照 (pure): 未翻訳キーのフォールバック (enに倒す)
- 境界値: 未知言語指定時のエラー文言

## 実装アプローチ
- **Outside-In**: E2E表示テスト (失敗) →統合 (解決順) →単体 (カタログ) →実装
- 文言は表示層 (`cli/report.rs`/`cli/views/doctor.rs`) に寄せ、集計ロジック (core) に言語を持ち込まない

## 見積もり
3pt (要チームでの見積もり)

## 技術的考慮事項
- 依存関係: `session_env.rs`の`AdvisorLanguage`/`parse_language`、config解決順 (`cli.md`)、GUIのi18n (`gui.md`/`web/assets/i18n.js`と重複させない)
- テスタビリティ: 文言解決はpureに隔離、ロケール・時刻は注入
- 非機能要件: jsonキーは国際化しない (原則5の相互運用性維持)、翻訳漏れはenフォールバックで落とさない
- 設計代替案: (a) doctor文言カタログ追加が最小 (推奨) / (b) 全view一括i18nは巨大化するので分割 (本PBIはdoctorのみ) / (c) 機械翻訳の動的差し込みは再現性がなく非推奨

## 実装者向け注記

### 現状コードの確認
```bash
grep -rn "AdvisorLanguage\|parse_language\|language" src/session_env.rs src/cli/ | head -30
grep -rn "language" docs/specs/cli.md | head -20
```
確認済み (2026-12-08): `language`はadvisor出力言語 (optimizeのみ) に使用され、report tablesは英語のまま。解決順は`--language`>config>英語の記載あり。doctor日本語化は未実装。

### 実装手順
1. E2E: ja/enのdoctor表示テストを書く (失敗確認)
2. 統合: 言語解決順のテストを書く
3. 単体: 文言カタログ+フォールバックのテストを書く
4. 実装: doctor表示層のみに適用 (他viewは対象外と明記)
5. spec更新: `docs/specs/cli.md`の言語解決・doctor節を同一PRで更新

### 落とし穴
- coreに言語分岐を持ち込まない (pure-join配置則と同趣旨: 表示はreport層)
- `cli/mod.rs`へのhelper追加禁止 (line-budget) — doctor文言は専用箇所へ
- 実データ由来の文言をテストに入れない

## Definition of Done
- [x] 全BDDシナリオが自動テストとして実装されパスする (`tests/doctor_language.rs` 8件＋`doctor.rs`単体テスト)
- [x] テストカバレッジが基準を満たす（E2E/統合/単体すべて）
- [x] コードレビュー完了（実装者セルフレビュー。第三者レビューは未実施）
- [x] リファクタリング完了（グリーン後。追加はテスト2件のみで表示層集約を維持）
- [x] ドキュメント更新済み（`docs/specs/cli.md`・`CHANGELOG.md`・本PBI・バックログ）
