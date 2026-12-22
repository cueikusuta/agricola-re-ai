# カード数スケーリングの実測（2026-12-18、Issue #2119 / C5）

> 目的: カードあり局面の固定費が **カード定義数に対してどう伸びるか**を、同じハーネス・同じ位置条件で測る。
> 最適化（`Arc` 化・索引化）の可否を判断するための測定であり、この文書自体はコード変更を含まない。

## 方法

- ハーネス: `src/bin/perf_baseline.rs`（`harness_version: 2`）に `cards_scale_{60,120,280}_2p_off_early` を追加。
  - デッキは `verified_basic_card_set(2)`（59 定義）を下限とし、`validate(2)` を通るカタログカードを上限まで足す。
  - 3 シナリオはいずれも **初期局面**（`position_identity.method = "initial"`, `moves = 0`）。120/280 枚デッキを 14 ラウンドまで進めることは保証されないため、全デッキが必ず到達する初期局面で比較する。
  - 対照は同じ初期局面の `cards_2p_off_early`（59 定義）。
- 実行: GitHub Actions ワークフロー `Step 0 Performance Baseline (#236)`、`quick=true`、ランナー `ubuntu-24.04` 標準 CPU。
  - run: https://github.com/cueikusuta/agricola-re-ai/actions/runs/50278244924
  - artifact: `perf-baseline-*`（90 日保持）。値はチェックランのアノテーションから取得した（下記「再現」）。
- 数値はハーネスの中央値（median）。**1 回の実行のみ**で、ばらつきの評価はしていない。

## 結果（2 人・ボードはカードなし・初期局面）

| シナリオ | 定義数 | `clone` µs | `observation` µs | `sample_game` µs | `definition()` µs | `save_json` B |
|---|---:|---:|---:|---:|---:|---:|
| `cards_2p_off_early` | 59 | 3.4 | 5.8 | 21.7 | 0.056 | 74,745 |
| `cards_scale_60_2p_off_early` | 60 | 3.3 | 5.6 | 21.2 | 0.057 | 75,619 |
| `cards_scale_120_2p_off_early` | 120 | 5.2 | 12.3 | 52.7 | 0.104 | 149,941 |
| `cards_scale_280_2p_off_early` | 280 | 10.0 | 32.7 | 161.9 | 0.230 | 341,219 |

参考（同じ実行の 59 枚デッキ、局面だけ進めたもの。カード数一定でラウンドが進む場合の水準）:

| シナリオ | 定義数 | 合法手 | `clone` µs | `observation` µs | `sample_game` µs |
|---|---:|---:|---:|---:|---:|
| `cards_2p_off_early` | 59 | 10 | 3.4 | 5.8 | 21.7 |
| `cards_2p_off_mid` | 59 | 15 | 24.1 | 5.9 | 24.2 |
| `cards_2p_off_late` | 59 | 22 | 47.4 | 6.2 | 25.2 |

## 読み取り

1. **カード由来コストは「固定費」ではなく、カード数にほぼ比例して伸びる。**
   59 → 280 枚（4.7 倍）で `sample_game` は 7.5 倍、`observation` は 5.6 倍、`clone` は 2.9 倍。
   `definition()` の単発コストは 0.056 → 0.230 µs と **4.1 倍**で、定義数比（4.7 倍）にほぼ一致する。これは `CardSet::definition()` が線形走査であることと整合する。
2. **`clone` の伸びはカード数だけでは説明できない。** 59 枚でもラウンド後半は 47.4 µs（early の 14 倍）で、局面の複雑さ（合法手・ボード状態）の寄与が大きい。カード数は `clone` の二次的な要因である。
3. **`sample_game` の伸びが最も大きい。** 280 枚では 161.9 µs。仮に 1 シミュレーションあたり数十 µs の世界だと、1 手の探索コストに対して無視できない比率になる。
   - 既存アーカイブ `docs/perf/baseline-*.json` の 10 秒探索は約 12,000 sims/s（後半局面）で、1 シミュレーション ≈ 83 µs。**ただし局面が違うため、この比較は「桁の目安」であり、比率の主張ではない。**
4. `legal_spaces` は 4 シナリオすべて 10 で、初期局面の合法手は同じ。差はデッキの大きさだけに由来する。

**未計測（正直な記録）**: `sample_game` 内部の内訳（定義 clone / 手札分配 / `search_from_parts` / 検証）は分離していない。`definition()` の呼び出し回数も測っていない。したがって「伸びの主因が線形な `definition()` 走査である」ことは **整合する仮説**であり、証明ではない。

## 判断（Issue #2119 の受入条件に対する結論）

| 条件 | 判定 |
|---|---|
| `sample_game` / `observation` のカード由来コストが探索 1 手の 10% 以上 | **満たす見込み（要確認）**。280 枚で `sample_game` 162 µs、`observation` 33 µs。探索 1 手の実測内訳は未取得 |
| `definition()` の集計が `apply` の 10% 以上 | **未判定**。呼び出し回数を計測していない |

→ 次の一手は **`CardSet` の定義索引（`HashMap<CardId, usize>`）を 1 本の PR で試す**こと。`definitions` の並びは変えないため serde 形・`content_hash`・`state_hash` は不変で、`definition()` の線形走査だけを置き換えられる。効果は本ハーネスの `definition_lookup_*` と `cards_scale_*` で直接確認できる。
ただしこれは **本 PR（測定のみ）の範囲外**であり、実装するなら別 Issue とする。`Arc` 化は `observation` の JSON 形（`card_definitions` 配列）に触れるため、索引化の結果を見てから判断する。

## 再現

```bash
gh workflow run "Step 0 Performance Baseline (#236)" -f quick=true \
  --ref <branch>
# 成功後、チェックランのアノテーションに各シナリオの中央値が出る
ID=$(gh api "repos/cueikusuta/agricola-re-ai/commits/<sha>/check-runs" \
  --jq '.check_runs[] | select(.name|test("Perf baseline")) | .id' | head -1)
gh api repos/cueikusuta/agricola-re-ai/check-runs/$ID/annotations \
  --jq '.[] | "\(.title) :: \(.message)"'
```

artifact（`perf-baseline-<sha>`）には `baseline.json` / `baseline_timing.json` / `baseline_alloc.json` が入る。長期保存する場合は `docs/perf/README.md` の規約どおり、このディレクトリへ `baseline-<full-sha>.json` として追加する（本ファイルはアノテーションから転記した要約であり、生 JSON の代替ではない）。
