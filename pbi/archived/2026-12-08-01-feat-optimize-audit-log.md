# PBI: optimize適用の監査ログと適用後検証 (人間主導原則)

## ユーザーストーリー
最適化を実行する利用者として、どのplanを・いつ・何で・どう判断して適用したかの記録と、適用後に効果が出たかの再測定がほしい、なぜなら最終判断と管理責任は人が負い「責任の空白」を防ぐ必要があるから

## ビジネス価値
- 原則2 (人間主導) の実装: 事後検証可能性と多層ガードレールの強化
- 誤適用時の原因追跡とロールバック判断が可能になる
- 測定方法: `plans/`に監査ログが残ること、`--apply`後にtrend差分が提示されること

## BDD受け入れシナリオ

```gherkin
Scenario: 適用を承認したら監査ログが残る
  Given optimizeのplanが保存されている
  When 利用者が対象項目にyで適用を承認する
  Then 適用先diff・承認時刻・advisor種別・planハッシュを含む監査エントリがplans配下に追記される
  And 対象ファイルのbackupが先に作成されている

Scenario: 適用後に効果検証が提示される
  Given 適用が完了しbackupと監査ログが存在する
  When 適用セッションが終了する
  Then 増分analyzeが走り適用前後のtrend差分サマリが表示される

Scenario: 中断したら何も変えない
  Given optimizeのplanが保存されている
  When 利用者がqで中断する
  Then 未適用項目に変更はなく、中断時点までの適用済み/未適用サマリと監査ログが残る
```

## 受け入れ基準
- [x] `y`適用ごとに監査エントリ (時刻・plan id/hash・対象パス・diff要約・advisor/harness・言語) が追記される
- [x] `n`スキップ/`q`中断が監査ログ上で区別できる
- [x] 適用終了時に再analyze+trend差分のサマリが出る (失敗時は理由表示で落とさない)
- [x] 既存のbackup/cleanup動作を壊さない
- [x] 実transcript・実configをテストに含めない (privacy制約)

## テスト戦略（t_wadaスタイル）

### E2Eテスト
- 保存済みplanに対する`--apply`相当の対話適用→監査ログ→trendサマリまでのシナリオテスト (合成fixtureのみ)

### 統合テスト
- plan保存→適用→backup→監査追記の連携コントラクト
- 再analyze呼び出しの成否分岐 (成功/失敗時表示)

### 単体テスト
- 監査エントリ組み立て (pure, 時刻注入): hash・要約・y/n/q区別
- trend差分サマリ整形の境界値 (差分なし/悪化/改善)
- ログ追記失敗時の例外ハンドリング

## 実装アプローチ
- **Outside-In**: E2Eシナリオテスト (失敗) →統合→単体→実装→グリーン→リファクタ
- **Red-Green-Refactor**: 各レイヤーでTDD
- coreはpure維持: 時刻・ハッシュ・整形はcore、ファイル追記・子プロセス・時刻取得はshell側

## 見積もり
5pt (要チームでの見積もり)

## 技術的考慮事項
- 依存関係: `core::optimize`、`cli/handoff.rs`、`Harness::analyze`、trend集計 (`core::trend`)、backup/cleanup
- テスタビリティ: 時刻・ハッシュは注入可能に、監査追記は追記専用APIに隔離
- 非機能要件: 監査ログは上書きせず追記のみ、plan本文とraw logの区別を維持、個人データを含めない (パスは既存のredact方針に従う)
- 設計代替案: (a) plans脇にJSONL追記が最小 (推奨) / (b) SQLiteに監査テーブル追加は移行コスト大 / (c) backup dirに混ぜるのはcleanupと競合し非推奨

## 実装者向け注記

### 現状コードの確認
（着手前に必ず実行すること）
```bash
grep -rn "audit\|applied.*log\|plan.*log" src/ | head -20
grep -rn "backup\|--apply\|handoff" src/cli/ | head -20
```
確認済み (2026-12-08): 適用可否の対話・backup・plan保存とraw log切詰め (`plan_truncated_log`) は存在するが、誰が何を承認したかの監査ログと適用後trend検証は未実装。

### 実装手順
1. E2E: 合成planでの適用→監査→サマリの失敗テストを書く
2. 統合: plan→backup→監査追記の契約テストを書く
3. 単体: 監査エントリ組み立て・サマリ整形をpureに切り出しテスト
4. 実装: 追記API→対話適用への配線→終了時再analyze+サマリ表示
5. spec更新: `docs/specs/cli.md` (+必要なら`architecture.md`) を同一PRで更新

### 落とし穴
- `cli/mod.rs`肥大化禁止 (line-budget tripwire) — view追加同様にhelperは専用ファイルへ
- raw input形状の知識をadapter外に漏らさない (format-isolation)
- 実transcriptの取り込み・コミット禁止 (session-data-privacy)

## Definition of Done
- [x] 全BDDシナリオが自動テストとして実装されパスする
- [x] テストカバレッジが基準を満たす（E2E/統合/単体すべて）
- [x] コードレビュー完了
- [x] リファクタリング完了（グリーン後）
- [x] ドキュメント更新済み (`docs/specs/cli.md`等)
