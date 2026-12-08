# PBI: export bundleの安定契約化 (AI-Ready基盤)

## ユーザーストーリー
分析結果をAIや他ツールに渡したい利用者として、redacted bundleの安定したJSON契約がほしい、なぜならAI活用を前提に作り直し (AI-Ready) し、複数ツールに切り替え可能にしたいから

## ビジネス価値
- 原則1 (AI前提再設計) + 原則5 (自律性・多元性・相互運用性) の土台
- advisor・外部可視化がstore再parseなしに消費できる
- 測定方法: `export --format json`のスキーマがspecで固定され、契約テストで守られること

## BDD受け入れシナリオ

```gherkin
Scenario: 安定したJSONで受け渡せる
  Given analyze済みstoreがある
  When 利用者がexport --format jsonを実行する
  Then surfaces・events集計・所見を含むversion付きJSONが出力される
  And 個人データ・秘密情報は含まれない

Scenario: 契約破壊は検出される
  Given export JSONの契約テストがある
  When 出力フィールドの改名・削除が起きる
  Then 契約テストが失敗しspec更新なしではマージできない
```

## 受け入れ基準
- [ ] `docs/specs/`にexport契約 (version・フィールド・redact方針) が明記される
- [ ] `export --format json`が契約通りの出力を返す (stdoutはJSONのみ、freshnessはstderrの既存規約維持)
- [ ] 破壊的変更を検出する契約テストがある
- [ ] 実transcript・実config由来の値はテスト・specに含めない

## テスト戦略（t_wadaスタイル）

### E2Eテスト
- 合成store→`export --format json`→JSON Schema的検証のシナリオテスト

### 統合テスト
- views集計→export payload組み立てのコントラクト (version付与・redact適用)

### 単体テスト
- redact関数の境界値 (パス・引用・数値・秘密らしき文字列)
- version不一致・未知version受信時の例外ハンドリング

## 実装アプローチ
- **Outside-In**: E2Eのexport契約テスト (失敗) →統合→単体→実装
- typed payload (`cli/views`共有payload) を再利用し、二重導出しない (gui/webと同一発生源の原則維持)

## 見積もり
3pt (要チームでの見積もり)

## 技術的考慮事項
- 依存関係: `cli/views/*`のtyped payload、`export`コマンド、`storage.md`のredact方針
- テスタビリティ: redactはpure関数に隔離し合成fixtureで検証、時刻は注入
- 非機能要件: 後方互換はversion bumpで明示、unknown fieldは無視 (forward compatibilityと対称)
- 設計代替案: (a) 既存payload+versionラッパが最小 (推奨) / (b) 新規スキーマ新設は重複導出を生み非推奨 / (c) SQLiteごと配布はprivacy上不可

## 実装者向け注記

### 現状コードの確認
```bash
grep -rn "export\|redact" src/cli/ src/core/ | head -30
grep -rn "typed.*payload\|Serialize" src/cli/views/ | head -20
```
確認済み (2026-12-08): redacted bundle出力は存在するが、version付き安定契約としてのspec・契約テストはない。typed payload共有はCLI/web/GUIで既に実施。

### 実装手順
1. E2E: 合成storeでのexport契約テストを書く (失敗確認)
2. 統合: payload組み立て+redactの契約テストを書く
3. 単体: redact境界値テストを書く
4. 実装: version付与・契約固定・spec (`cli.md`/`storage.md`) 更新を同一PRで
5. GUIのexport (`2026-12-05-14-feat-gui-export.md`関連) との重複がないか確認

### 落とし穴
- stdout/stderr分離 (`--format json`時はstdoutにJSONのみ) を壊さない
- 実データをfixtureに混ぜない
- store schema変更ではなくexport契約の固定が目的 — 混同しない

## Definition of Done
- [ ] 全BDDシナリオが自動テストとして実装されパスする
- [ ] テストカバレッジが基準を満たす（E2E/統合/単体すべて）
- [ ] コードレビュー完了
- [ ] リファクタリング完了（グリーン後）
- [ ] ドキュメント更新済み
