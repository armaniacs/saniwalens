# PBI: briefing 編集 CLI（web の guide/briefing 編集の正本化）

## ユーザーストーリー

所見の運用メモを整えたい開発者として、briefing/guide の編集を CLI から
行いたい。なぜなら、web の編集経路（`guide.js`・`workflow.js`）は
ブラウザ前提で、スクリプトや GUI からの再利用に向かないから。

## 優先度

- 順位: 12 / 2026-12-05 起点の新規（web 廃止ラウンド Phase 1）
- RICE スコア: 0.5（Reach=1 / Impact=2 / Confidence=70% / Effort=3）
- 根拠: 対象は運用メモ利用者（Reach=1）。web 編集経路の洗い出しから
  始めるため Confidence=70%、Effort=3
- 依存: PBI 09 の後が望ましい。10/11 とは独立

## 背景

- 発生源: web 廃止設計書（Phase 1 CLI 充足）。対応する web 資産は
  `src/web/assets/guide.js`・`workflow.js` とその背後の編集系 API
- CLI に対話的 guide として `Tui` が存在するが、非対話・スクリプト可能な
  編集経路はない（2026-12-05 時点）

## 既実装確認（2026-12-05 時点・着手前チェック済み）

- web: guide/briefing の編集経路（`guide.js`・`workflow.js`＋背後の API）
- CLI: `Tui`（対話のみ）。非対話の編集サブコマンドなし

## BDD受け入れシナリオ

```gherkin
Scenario: briefing を CLI で編集する
  Given 編集対象の briefing がある
  When 編集サブコマンドを args/stdin で実行する
  Then web の編集経路と同じ結果になる
  And 非対話で完結する

Scenario: 不正な編集は拒否される
  Given 不正な内容がある
  When 編集サブコマンドを実行する
  Then web と同じ検証で拒否され、既存内容は変わらない
```

## 受け入れ基準

- [ ] briefing/guide 編集の CLI サブコマンドがある（args/stdin 化で
  スクリプト可能）。実体は web と同一の lib 経路（複製なし）
- [ ] web の同等経路と入出力一致のテストがある（正常・拒否の両腕）
- [ ] `cargo fmt --check`、`cargo clippy --all-targets --all-features -- -D warnings`、
  `cargo test` が green（証拠: 実行結果）

## テスト戦略（t_wadaスタイル）

### 単体テスト
- 編集の正常・拒否の両腕を `.expect` で pin
- web 一致テスト

### 統合テスト
- 既存 CLI スイートの無退行

### E2Eテスト
- なし

## 実装アプローチ

- **Outside-In**: (1) Step 0 で編集系エンドポイントを列挙 (2) RED→GREEN を
  経路ごとに (3) 一致テストで固定

## 見積もり

3（要チームでの見積もり）

## 技術的考慮事項

- 命名は既存 `Command` 列挙の語彙に合わせる（`Tui` との役割分担を明記）
- 対話前提の確認フローは `--yes`/`--dry-run` 語彙で非対話化する

## 実装者向け注記

### 現状コードの確認（着手前に必ず実行すること）

```bash
grep -n "POST\|PUT\|PATCH\|/api/briefing\|/api/guide\|/api/plan" src/web/api.rs | head -n 20
grep -rn "guide\|briefing" src/cli/ | grep -v "^Binary" | head -n 10
```

### 実装手順

1. Step 0 の列挙（対象経路の確定）
2. 経路ごとに RED→GREEN
3. 一致テスト
4. 検証 3 コマンド緑でコミット

### 落とし穴

- 既存内容の破壊は不可逆になりうる。dry-run を既定に寄せるか、
  バックアップ方針を PBI 内で決める

## Definition of Done

- [ ] 全 BDD シナリオが自動テストとして実装されパスする
- [ ] `cargo fmt --check` / `cargo clippy` / `cargo test` が green
- [ ] コードレビュー完了
- [ ] `docs/specs/cli.md` に新コマンドの契約を追記済み
