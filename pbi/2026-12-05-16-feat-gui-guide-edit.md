# PBI: GUI に guide/briefing 編集を移植する（web 廃止ラウンド Phase 2）

## ユーザーストーリー

所見の運用メモを整えたい開発者として、ネイティブウィンドウで
guide/briefing を編集したい。なぜなら、web の編集経路が消えた後も、
メモ運用の導線を GUI に残す必要があるから。

## 優先度

- 順位: 16 / 2026-12-05 起点の新規（web 廃止ラウンド Phase 2）
- RICE スコア: 0.3（Reach=1 / Impact=2 / Confidence=70% / Effort=5）
- 根拠: 対象は運用メモ利用者（Reach=1）。web 編集経路の全容把握と
  確認フローの写像が重く Effort=5。最後に回す
- 依存: PBI 12（briefing CLI）の後。対応する web 経路の削除を本 PBI に同梱する

## 背景

- 発生源: web 廃止設計書（Phase 2 GUI 移植）。web 資産は `guide.js`・
  `workflow.js` と背後の編集系 API。CLI `Tui` は対話 guide として残るが、
  本 PBI は非対話経路の GUI 写像が対象
- GUI に guide/briefing 編集 UI なし（2026-12-05 時点）

## 既実装確認（2026-12-05 時点・着手前チェック済み）

- CLI: PBI 12 の briefing 編集サブコマンド（本 PBI の前提）、`Tui`（対話）
- web: guide/briefing の編集経路
- GUI: 編集 UI なし

## BDD受け入れシナリオ

```gherkin
Scenario: GUI で briefing を編集する
  Given 編集対象の briefing がある
  When GUI で編集して保存する
  Then CLI と同じ結果になり、確認フロー（dry-run/承認）が同等に働く

Scenario: 対応する web 経路が消える
  Given GUI の編集が動く
  When 本 PBI が閉じる
  Then web の guide/briefing 編集経路（API＋資産＋e2e の該当部）は削除済みである
```

## 受け入れ基準

- [ ] guide/briefing 編集の IPC と UI がある。実体は PBI 12 と同一の
  lib 経路（複製なし）。確認フローは CLI の `--yes`/`--dry-run` 語彙と同等
- [ ] en/ja 辞書のキー対称＋CP932 ファミリ下限の更新（証拠: web-check 計数）
- [ ] `cargo test --workspace` / `e2e-gui.sh` / `node --check` /
  `bash -n` 全て緑（証拠: 実行結果）
- [ ] web の guide/briefing 編集経路の削除（API＋資産＋e2e 該当部。共有部は残す）
- [ ] spec gui.md と README 両言語を現実へ同期（証拠: コミット）

## テスト戦略（t_wadaスタイル）

### 単体テスト
- IPC の正常・拒否の両腕 pin
- 確認フロー（dry-run 既定）の pin

### 統合テスト
- web-check 拡張分＋smoke 拡張（編集画面結線）

### E2Eテスト
- `e2e-gui.sh` 維持。ブラウザ e2e は追加しない

## 実装アプローチ

- **Outside-In**: Slice 2–3a と同型。PBI 12 の方針（dry-run/バックアップ）に
  必ず従う

## 見積もり

5（要チームでの見積もり）

## 技術的考慮事項

- 既存内容の破壊は不可逆になりうる。確認フローの写像漏れは欠陥扱い
- 08-cleanup-confirm との役割分担（適用確認は PBI 05 側）を明記する

## 実装者向け注記

### 現状コードの確認（着手前に必ず実行すること）

```bash
grep -n "briefing\|guide" src/cli/mod.rs | head -n 10  # PBI 12 の着地点
ls src/web/assets/guide.js src/web/assets/workflow.js  # web 資産の規模感
grep -rn "guide\|briefing" gui/dist/app.js | head      # GUI 未実装の確認
```

### 実装手順

1. IPC の RED→GREEN（確認フロー含む）
2. UI＋辞書
3. CP932 下限更新＋smoke 拡張＋web 側削除
4. docs 同期＋全ゲート緑でコミット

### 落とし穴

- 08-cleanup-confirm / 09-cleanup-confirm 等の web e2e との対応付けを
  削除前に記録する（移管漏れ防止）
- `Tui` との役割重複の説明を README に 1 行残す

## Definition of Done

- [ ] 全 BDD シナリオが自動テストまたは実行証拠として担保されている
- [ ] `cargo test --workspace` / `e2e-gui.sh` / `web-check` が全て緑
- [ ] コードレビュー完了（SDD のタスクレビュー + ブランチ全体レビュー）
- [ ] グリーン後のリファクタリング完了
- [ ] README（両言語）と spec gui.md の同期済み
