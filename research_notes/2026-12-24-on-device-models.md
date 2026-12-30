# On-device models and runtimes for an iPhone 17 Pro (Max) phone-control agent (state: 2026-12-24)

Conventions used below:
- "17 Pro" = iPhone 17 Pro (`iPhone18,1`, A19 Pro, 12 GB). "18 Pro" = iPhone 18 Pro (`iPhone19,2`, newer chip). Numbers from the 18 Pro, iPhone Air or Mac are labelled and are **not** 17 Pro numbers. No measurement was found for the 17 Pro **Max** itself.
- "pp / tg" = prompt processing (prefill) / token generation, in tokens/s.
- "[vendor]" = published by the model's or runtime's own maker.
- "[community]" = a third-party repo or developer report.
- One agent step = 1,500 to 3,000 prompt tokens + 30 to 80 output tokens.

## Q1. Best small models (tool calling and mobile GUI control, up to ~4B active)

### Takeaway
The strongest phone-control scores at this size belong to GUI-specialised **vision** models (GUI-Owl-1.5-2B, then UI-Venus-1.5-2B, MAI-UI-2B, Sico-GUI). The best small **tool callers** are text models (LFM3-1.7B, MiniCPM5-2B), neither of which lists Turkish. No published phone benchmark was found for a ≤4B model that reads a text accessibility tree, which is exactly the planned design.

### Cited Findings

**GUI-specialised small models (all take screenshots)**

| Model | Params / Q4 size | License | AndroidWorld | MobileWorld | Source |
|---|---|---|---|---|---|
| GUI-Owl-1.5-2B-Instruct | 2B; 1.11 GB Q4_K_M + 0.45 GB mmproj (Q8) | MIT | 67.9 [vendor] | 31.3 [vendor] | [report](https://arxiv.org/html/2602.16855), [GGUF](https://huggingface.co/mradermacher/GUI-Owl-1.5-2B-Instruct-GGUF) |
| GUI-Owl-1.5-4B-Instruct | 4B | MIT (family) | 69.8 [vendor] | 32.3 [vendor] | [report](https://arxiv.org/html/2602.16855) |
| UI-Venus-1.5-2B | 2B | Apache-2.0 | 55.6 [vendor] | not reported here | [report](https://arxiv.org/html/2602.09082), [card](https://huggingface.co/inclusionAI/UI-Venus-1.5-2B) |
| MAI-UI-2B | 2.13B; 1.11 GB Q4_K_M | Apache-2.0 | 49.1 [vendor] | ~11.1 (derived, see below) | [report](https://arxiv.org/html/2512.22047), [card](https://huggingface.co/Tongyi-MAI/MAI-UI-2B) |
| ClawGUI-2B | 2.44B | Apache-2.0 | not found | 17.1 (GUI-only) | [card](https://huggingface.co/SugarVapeur/ClawGUI-2B) |
| Sico-GUI-2B / 4B (Microsoft, Dec 2026, from Qwen3.5) | 2B / 4B | MIT | 41.1 / 54.3 [vendor], untuned base 12.1 / 37.4 | none | [card](https://huggingface.co/microsoft/Sico-GUI-4B) |
| Ferret-UI Lite (Apple) | 3B | weights not found | 28 | none | [paper](https://arxiv.org/html/2509.26539) |
| GELab-Zero-4B | 4B | Apache-2.0 | 63.9 | 10.9 | [table in](https://arxiv.org/html/2602.16855), [card](https://huggingface.co/stepfun-ai/GELab-Zero-4B-preview) |

- ClawGUI-2B reaches 17.1% on MobileWorld GUI-Only, "outperforming the same-scale MAI-UI-2B baseline by 6.0%", which puts MAI-UI-2B at about 11.1% — search summary of [ClawGUI](https://huggingface.co/SugarVapeur/ClawGUI-2B) / MobileWorld literature; treat as low confidence.
- Too large for this budget: AutoGLM-Phone-9B (MIT) — [GGUF](https://huggingface.co/Mungert/AutoGLM-Phone-9B-GGUF).

**General small models**
- LFM3-1.7B (released 2026-10-23): 1.73B, text-only, hybrid (gated convolution + sliding + global attention), 256K context, "about 1 GB" at 4-bit, LFM Open License v1.0, built for tool calling; vendor says not for complex multi-step reasoning. Language list: en, ar, zh, fr, de, it, ja, ko, pt, es, vi, th, id, hi, ru, pl (**no Turkish**) — [model card](https://huggingface.co/LiquidAI/LFM3-1.7B). Q4_K_M GGUF 1.1 GB — [GGUF repo](https://huggingface.co/LiquidAI/LFM3-1.7B-GGUF). Vision (LFM3-VL-2B), audio and omni variants exist — [LFM3-VL-2B](https://huggingface.co/LiquidAI/LFM3-VL-2B).
- BFCL V4 (run by Liquid, so vendor-biased): LFM3-1.7B 71.39; MiniCPM5-2B 62.65; Qwen3.5-9B 62.83; LFM2.5-2.6B 55.89; Qwen3.5-4B 55.12; Gemma 4 E4B 48.25. ToolSandbox: 80.36 / 68.16 / 76.41 / 78.04 / 75.40 / 69.27 in the same order — [Liquid LFM3 blog](https://www.liquid.ai/blog/lfm3).
- LFM2.5-2.6B: 2.69B, text-only, LFM license, 1.67 GB Q4_K_M, no Turkish — [card](https://huggingface.co/LiquidAI/LFM2.5-2.6B), [GGUF](https://huggingface.co/LiquidAI/LFM2.5-2.6B-GGUF).
- LFM2.5-8B-A1B: 8.3B total / 1.5B active MoE, no Turkish, has a 328M speculative drafter — [card](https://huggingface.co/LiquidAI/LFM2.5-8B-A1B).
- MiniCPM5-2B (2026-09): ~2.5B dense, text-only, Apache-2.0, languages en + zh only, tool calling focus, 1.56 GB Q4_K_M — [card](https://huggingface.co/openbmb/MiniCPM5-2B), [GGUF](https://huggingface.co/openbmb/MiniCPM5-2B-GGUF).
- Gemma 4 E2B: 2.3B effective (5.1B with embeddings), text+image+audio, native function calling, 140+ languages, Apache-2.0 — [card](https://huggingface.co/google/gemma-4-E2B-it). Q4_K_M GGUF 3.11 GB — [GGUF](https://huggingface.co/unsloth/gemma-4-E2B-it-GGUF); LiteRT-LM build 2.58 GB — [LiteRT card](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm).
- Gemma 4 E4B: 4.5B effective (8B with embeddings); 4.98 GB Q4_K_M; 3.65 GB LiteRT-LM — [card](https://huggingface.co/google/gemma-4-E2B-it), [GGUF](https://huggingface.co/unsloth/gemma-4-E4B-it-GGUF), [LiteRT card](https://huggingface.co/litert-community/gemma-4-E4B-it-litert-lm).
- Qwen3.5 small (0.8B / 2B / 4B): vision-language, hybrid (Gated DeltaNet + attention), Apache-2.0, "201 languages and dialects"; 2B Q4_K_M 1.28 GB, 4B 2.74 GB — [4B card](https://huggingface.co/Qwen/Qwen3.5-4B), [2B GGUF](https://huggingface.co/unsloth/Qwen3.5-2B-GGUF), [4B GGUF](https://huggingface.co/unsloth/Qwen3.5-4B-GGUF).
- Newer Qwen generations seen on Hugging Face (3.6: 27B/35B-A3B; Qwen4: 35B-A3B) showed no official small sizes in a download-sorted search — [HF search](https://huggingface.co/models?search=Qwen4).
- Needle (Cactus): 26M parameters, encoder-decoder, MIT, single-shot function calling; vendor claims 6,000 pp / 1,200 tg on Cactus — [card](https://huggingface.co/Cactus-Compute/needle).
- FunctionGemma 270M: 268M parameters, Gemma license, gated repo — [HF](https://huggingface.co/google/functiongemma-270m-it).
- Artificial Analysis mobile set (Aug 2026, launch data): LFM2.5-2.6B and Nanbeige4.2-3B tie at 63 average; on iPhone 17 Pro a 1,024-token prompt + 256-token answer takes 8.0 s / 2.3 GB for LFM2.5-2.6B and 21.4 s / 4.0 GB for Nanbeige; Qwen3.5-9B non-reasoning is the top tool caller (77% BFCL subset) — [Artificial Analysis](https://artificialanalysis.ai/articles/mobile-phone-intelligence-inference).

### Inferences
- For a "text tree in, JSON action out" design, no off-the-shelf model is proven. GUI models expect screenshots and their own prompt and action format (Sico-GUI states it was trained against a specific system prompt).
- The Sico-GUI result (2B: 12.1 → 41.1 on AndroidWorld) shows that an untuned general 2B is very weak at phone control and that fine-tuning matters more than model choice.
- Gemma 4 and Qwen3.5 are the realistic choices if Turkish task text and Turkish UI strings matter. "201 languages" very likely includes Turkish, but the card excerpt read did not list it by name.

### Gaps
- Turkish quality: no Turkish benchmark was checked for any of these models.
- Not checked or not found: Phi-4-mini / SmolLM3 tool scores (old, not competitive candidates), Step-GUI, AutoGLM-Phone benchmark values, Holo-3.1 0.8B/4B scores, newer UI-TARS.
- GUI-Owl-1.5 numbers come from the vendor's own harness; independent reproduction of the 2B score was not found.

## Q2. Runtimes on iPhone and measured speed

### Takeaway
On A19 Pro GPU or Neural Engine, 2B-class 4-bit models process roughly 2,500 to 4,500 prompt tokens/s and generate 35 to 65 tokens/s. CPU-only is about 5x slower at prefill (Gemma 4 E2B: 532 pp / 25 tg). Runtime choice changes results by up to 10x for the same model.

### Cited Findings

**17 Pro, GPU**

| Model (quant) | Runtime | pp | tg | Prompt / note | Source |
|---|---|---|---|---|---|
| Gemma 4 E2B | LiteRT-LM GPU | 2,878 | 56.5 | 1024/256, TTFT 0.3 s, 1,450 MB [vendor] | [card](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm) |
| Gemma 4 E2B (wNa8o8) | LiteRT-LM GPU | 2,708 | 50.4 | ~1,100-token prompt, n=11 | [edge-llm-bench CSV](https://github.com/john-rocky/edge-llm-bench/blob/main/results/summary/device-runs.csv) |
| Gemma 4 E2B | LiteRT-LM GPU | 4,467 | 61.6 | 1024/256 native benchmark | same CSV |
| Gemma 4 E4B | LiteRT-LM GPU | 1,189 | 25.1 | 3,380 MB [vendor] | [card](https://huggingface.co/litert-community/gemma-4-E4B-it-litert-lm) |
| Gemma 4 E4B (INT4 QAT) | LiteRT-LM GPU | 1,577 | 25.8 | 1024/256 | [CSV](https://github.com/john-rocky/edge-llm-bench/blob/main/results/summary/device-runs.csv) |
| LFM2-2.6B (int4; not 2.5) | LiteRT-LM GPU | 936 | 34.9 | 1024/256 | same CSV |
| LFM2-700M (int4) | LiteRT-LM GPU | 2,787 | 92.5 | 1024/256 | same CSV |
| LFM2.5-350M (int4) | LiteRT-LM GPU | 5,038 | 144 | 1024/256 | same CSV |
| Qwen3.5-2B (int8) | LiteRT-LM GPU | 407 | 26.1 | 1024/256 | same CSV |
| Qwen3.5-2B (Q4_K_M) | llama.cpp | 2,504 | 38.7–39.1 | May 2026, debug build, flagged hot | [bench RESULTS](https://github.com/john-rocky/apple-silicon-llm-bench/blob/main/RESULTS.md) |
| Qwen3.5-2B (MLX 4-bit) | MLX Swift | (short prompt only) | 61.2 | same caveats | same |
| Gemma 4 E2B (Q4_K_M) | llama.cpp | 1,711 | 38.9 | short chat | [LEADERBOARD](https://github.com/john-rocky/apple-silicon-llm-bench/blob/main/LEADERBOARD.md) |
| Gemma 4 E2B | MLX / LiteRT-LM | 3,274 / 3,513 | 49.1 / 61.1 | p=1024, July 2026 | [iPhone results](https://github.com/john-rocky/apple-silicon-llm-bench/blob/main/docs/results-iphone.md) |
| Qwen3-4B (MLX 4-bit) | MLX Swift | n/a | 28.0 | short chat | [LEADERBOARD](https://github.com/john-rocky/apple-silicon-llm-bench/blob/main/LEADERBOARD.md) |

**17 Pro, Neural Engine**

| Model | Runtime | pp | tg | Memory | Source |
|---|---|---|---|---|---|
| Gemma 4 E2B (4-bit palettised, ctx 2048) | Core AI ANE | 3,190 (1024) / 4,092 (1107) | 46.7 | ~1.5 GB | [CSV](https://github.com/john-rocky/edge-llm-bench/blob/main/results/summary/device-runs.csv), 2026-10-09 |
| Qwen3-0.6B | Core AI ANE | 4,000–5,000 | 66 | 1.08 GB | same |
| Qwen3-4B (mixed 4/8-bit, ctx 2048) | Core AI ANE | 821 (1338) | 21.3 | 3.3 GB | same |
| Llama 3.2 3B (4-bit) | Core AI ANE | ~890 | 38 | 2.5 GB | [RESULTS](https://github.com/john-rocky/apple-silicon-llm-bench/blob/main/RESULTS.md) |

**CPU only**
- 17 Pro, Gemma 4 E2B, LiteRT-LM CPU (4 threads): 532 pp, 25.0 tg, TTFT 1.9 s, 607 MB [vendor] — [card](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm).
- 17 Pro, Gemma 4 E4B, LiteRT-LM CPU: 159 pp, 9.7 tg, TTFT 6.5 s [vendor] — [card](https://huggingface.co/litert-community/gemma-4-E4B-it-litert-lm).
- 17 Pro, LFM2.5-350M, Cactus CPU: 797 pp, 140 tg, 75 MB [vendor] — [Cactus](https://www.cactuscompute.com/blog/lfm2-5-350m).
- **18 Pro (not 17 Pro)**, llama.cpp CPU, 1024/256: Gemma 4 E2B Q4_K_M 855 pp / 27 tg; Qwen3.5-0.8B 837 / 73; LFM2-2.6B 318 / 31; Gemma 4 E4B 276 / 14 — [CSV](https://github.com/john-rocky/edge-llm-bench/blob/main/results/summary/device-runs.csv).

**A19 Pro GPU neural accelerators vs A18 Pro** (llama.cpp Metal, Llama 1B Q4_0) — [discussion #4508](https://github.com/ggml-org/llama.cpp/discussions/4508)
- iPhone 16 Pro (A18 Pro, 6-core GPU, 8 GB): pp512 648, tg128 69.8.
- iPhone Air (A19 Pro, 5-core GPU, 12 GB): pp512 1,811, tg128 87.3.
- Same pair-up, 3B phi2 Q8_0 pp: 180 → 597. 7B Q4_0: 94 → 259.

**Thermal throttling**
- 17 Pro, Gemma 4 E2B, 10 minutes continuous, unplugged, July 2026: LiteRT-LM GPU 57.1 → 35.4 tg; MLX GPU 45.7 → 25.1 — [README](https://github.com/john-rocky/apple-silicon-llm-bench).
- Older run (June 2026, debug builds, superseded): ANE kept 67% (33 → 22), MLX 38%, LiteRT-LM 48% — [sustained](https://github.com/john-rocky/apple-silicon-llm-bench/blob/main/docs/results-sustained.md).
- llama.cpp kept the least of its burst rate (54%) and drew about twice the power of other builds — [iPhone results](https://github.com/john-rocky/apple-silicon-llm-bench/blob/main/docs/results-iphone.md).

**Prefix caching**
- In llama.cpp, recurrent/hybrid models cannot roll KV state back to an arbitrary position, so reuse relies on saved checkpoints — [rig-llama-cpp checkpoint notes](https://docs.rs/crate/rig-llama-cpp/0.1.4/source/src/checkpoint.rs). An open bug shows Qwen3.5-2B "forcing full prompt re-processing due to lack of cache data" on every request — [llama.cpp #24714](https://github.com/ggml-org/llama.cpp/issues/24714).

**Speculative decoding**
- LiteRT-LM has Gemma 4 MTP drafters on CPU and GPU on mobile and lists Swift support; Google says ANE MTP can give up to ~2x decode depending on prompt — [LiteRT-LM](https://github.com/google-ai-edge/LiteRT-LM), [E2B card](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm).
- Drafters also exist for MiniCPM5-2B ([DSpark](https://huggingface.co/openbmb/MiniCPM5-2B-DSpark)) and LFM2.5-8B-A1B ([card](https://huggingface.co/LiquidAI/LFM2.5-8B-A1B)).

**Stability notes**
- Google's LiteRT-LM Swift API is "Early Preview" — [README](https://github.com/google-ai-edge/LiteRT-LM).
- Community cards report GPU engine-creation failures on iPhone for some LiteRT-LM files (LFM2.5-2.6B) — [card](https://huggingface.co/litert-community/LFM2.5-2.6B). Qwen3.5-2B in LiteRT-LM peaks ~5.3 GB on 17 Pro GPU — [card](https://huggingface.co/litert-community/Qwen3.5-2B).
- Core AI is new in iOS 27; compute unit is fixed by export shape (static = ANE, dynamic = GPU) — [Core AI results](https://github.com/john-rocky/apple-silicon-llm-bench/blob/main/docs/results-core-ai.md). iOS 27 improves ANE loading of >1 GB models — [release notes](https://developer.apple.com/documentation/ios-ipados-release-notes/ios-ipados-27-release-notes).

### Inferences
- For a short-output, long-prompt workload, prefill matters as much as decode. LiteRT-LM (GPU) and Core AI (ANE) are the best measured choices for Gemma 4; MLX/llama.cpp are easier for trying arbitrary models.
- Speculative decoding saves little here: decode is 30 to 80 tokens.
- An agent is bursty (1 to 3 s inference, then waiting for the UI), so it should throttle less than the 10-minute continuous test. Not measured.

### Gaps
- No ExecuTorch iPhone 17 Pro LLM numbers were collected.
- No iPhone 17 Pro speed found for LFM3-1.7B, MiniCPM5-2B, LFM2.5-2.6B (pp/tg split) or any GUI model. No vision-encoder latency per screenshot on iPhone.
- No measured prefix-cache speed-up on iPhone for any runtime; MLX Swift and LiteRT-LM cache behaviour for hybrid/sliding-window models was not verified.

## Q3. Realistic latency for one step on A19 Pro

### Takeaway
Foreground, GPU or ANE, a 2B model takes about **1 to 3 s** per step (about 2 to 4.5 s once hot). CPU-only takes about **4 to 9 s**. A 4B model takes about 2.5 to 7.5 s on GPU/ANE.

### Cited Findings (inputs)
- Speeds come from the Q2 tables: [LiteRT E2B card](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm), [E4B card](https://huggingface.co/litert-community/gemma-4-E4B-it-litert-lm), [edge-llm-bench CSV](https://github.com/john-rocky/edge-llm-bench/blob/main/results/summary/device-runs.csv), [bench RESULTS](https://github.com/john-rocky/apple-silicon-llm-bench/blob/main/RESULTS.md).
- Sustained factor 35.4/57.1 = 0.62 (LiteRT-LM GPU) — [README](https://github.com/john-rocky/apple-silicon-llm-bench).

### Inferences (arithmetic, not measurements)
Formula: `t = uncached_prompt_tokens / pp + output_tokens / tg`. Low = 1,500 prompt + 30 output; high = 3,000 + 80. "Cached" assumes an 800-token static prefix (system prompt, tool schema, task) is reused, so 700 (low) or 2,200 (high) tokens are processed. The 800 figure is an assumption. Excludes model load, tokenisation, screen-tree capture and UI wait.

| Candidate (backend, pp / tg) | No cache, low → high | Cached, low → high |
|---|---|---|
| Gemma 4 E2B, LiteRT GPU (2,708 / 50.4) | 0.55+0.60 = **1.2 s** → 1.11+1.59 = **2.7 s** | 0.26+0.60 = 0.9 → 0.81+1.59 = 2.4 s |
| same, thermally sustained (×1/0.62) | 1.9 → 4.4 s | 1.4 → 3.9 s |
| Gemma 4 E2B, Core AI ANE (3,190 / 46.7) | 0.47+0.64 = **1.1 s** → 0.94+1.71 = **2.7 s** | 0.9 → 2.4 s |
| Gemma 4 E2B, CPU (532 / 25.0) | 2.82+1.20 = **4.0 s** → 5.64+3.20 = **8.8 s** | 2.5 → 7.3 s |
| Qwen3.5-2B, llama.cpp GPU (2,504 / 38.7) | 1.4 → 3.3 s | 1.1 → 2.9 s (only if cache reuse works) |
| Qwen3.5-2B, LiteRT int8 GPU (407 / 26.1) | 4.8 → 10.4 s | 2.9 → 8.5 s |
| LFM2-2.6B proxy, LiteRT GPU (936 / 34.9) | 2.5 → 5.5 s | 1.6 → 4.6 s |
| Gemma 4 E4B, LiteRT GPU (1,189 / 25.1) | 2.5 → 5.7 s | 1.8 → 5.0 s |
| Qwen3-4B, Core AI ANE (821 / 21.3) | 3.2 → 7.4 s | 2.3 → 6.4 s |
| Gemma 4 E4B, CPU (159 / 9.7) | 12.5 → 27 s | 7.5 → 22 s |

- LFM3-1.7B: no 17 Pro measurement. Its size suggests it should fall near the 2B rows, but that is not evidence.
- The Core AI bundles measured used a 2,048-token context; a 3,000-token prompt needs a 4k export (Google ships a 4k ANE `.litertlm`, per the [E2B card](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm)), so the "high" ANE figures are extrapolations.
- Screenshot-based GUI models add vision-encoder time and many image tokens. A full-resolution phone screenshot in a Qwen-VL style model is on the order of 3,000 tokens (roughly width/32 × height/32), so downscaling is required. Not measured.

### Gaps
- No end-to-end measured agent step on an iPhone was found.
- No cloud-model latency figures were collected (needed for a full local-versus-cloud comparison).

## Q4. Memory limits and background behaviour

### Takeaway
An app on a 12 GB iPhone 17 Pro gets about **3.4 GB by default and about 6 GB with `increased-memory-limit`**, not 12 GB. 2B models fit comfortably; 4B models need the entitlement.

### Cited Findings
- iPhone 17 Pro on iOS 27, measured with `os_proc_available_memory()`: 3,376 MB default, 6,144 MB with the increased-memory-limit entitlement — [callstackincubator/ai PR #331](https://github.com/callstackincubator/ai/pull/331) [community]. An Apple forum report also sees ~6 GB, ~6,656 MB with the debugging limit entitlement (from search summary of [developer forums](https://developer.apple.com/forums/tags/ios?page=14)).
- Apple: the entitlement raises the limit only on some devices; call `os_proc_available_memory` — [entitlement doc](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.kernel.increased-memory-limit).
- A community card used both `increased-memory-limit` and `extended-virtual-addressing` for large GPU models on iPhone (there on an 18 Pro, limit 6 GiB, peak 5.92 GB) — [card](https://huggingface.co/litert-community/Qwen3.5-4B-3D-Coder).
- Neural Engine memory is now charged to the app process in iOS 27 (previously the system) — [release notes](https://developer.apple.com/documentation/ios-ipados-release-notes/ios-ipados-27-release-notes).
- Footprints: Gemma 4 E2B LiteRT GPU 1,450 MB, CPU 607 MB; E4B GPU 3,380 MB — [E2B](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm), [E4B](https://huggingface.co/litert-community/gemma-4-E4B-it-litert-lm). mmap'd weights (llama.cpp) are not charged to footprint although they occupy RAM — [iPhone results](https://github.com/john-rocky/apple-silicon-llm-bench/blob/main/docs/results-iphone.md).

### Inferences
- The 17 Pro Max very likely has the same limits as the 17 Pro (same chip and RAM). Not measured.
- E4B on GPU (3,380 MB) is at or above the default limit, so it needs the entitlement.
- A backgrounded app is normally suspended within seconds unless it holds a background execution mode such as `BGContinuedProcessingTask`, and a large suspended process is a likely jetsam target. This is general iOS behaviour, not verified in this research.

### Gaps
- No measurement of the per-app limit **while in the background**.

## Q5. Inference while another app is frontmost (decisive platform question)

### Takeaway
On iPhone, **GPU is effectively unavailable in the background**. **Neural Engine works only with the iOS 27 entitlement `com.apple.developer.background-tasks.continued-processing.inference`**. **CPU is allowed** as long as the process is kept running. No published LLM token-rate measured in the background was found.

### Cited Findings
- iOS 27 release notes (Core AI section): "The system now restricts background access to the Neural Engine, similar to GPU usage restrictions"; background ANE access requires `com.apple.developer.background-tasks.continued-processing.inference` — [Apple release notes](https://developer.apple.com/documentation/ios-ipados-release-notes/ios-ipados-27-release-notes).
- Entitlement page: lets a `BGContinuedProcessingTask` finish inference on the ANE; "The system also requires the entitlement for any Neural Engine access while your app is in the background, regardless of whether it's running a continued background task." Works with Core AI, Core ML, MPSGraph — [entitlement doc](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.background-tasks.continued-processing.inference).
- Background GPU needs `...continued-processing.gpu` and only works on devices where `BGTaskScheduler.supportedResources` contains `.gpu` — [doc](https://developer.apple.com/documentation/backgroundtasks/performing-long-running-tasks-on-ios-and-ipados), [entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.background-tasks.continued-processing.gpu).
- Developers report `.gpu` unsupported on every iPhone tested (incl. 15 Pro, 16 Pro) and that Apple DTS says background GPU is iPad M3+ only (second-hand) — [developer forums](https://developer.apple.com/forums/tags/backgroundtasks?page=4) [community, unverified].
- `BGContinuedProcessingTask` must start in the foreground from a user action, shows a Live Activity with progress, can be cancelled by the user or expired by the system, and may do intensive CPU work in the background — [Apple doc](https://developer.apple.com/documentation/backgroundtasks/performing-long-running-tasks-on-ios-and-ipados).
- One community data point: a speech model (not an LLM) on iPhone 16 Pro, iOS 27.3, ran in background at what looks like ANE speed (26 s of audio in 0.23 s, 2026-12-04) **although the app did not yet hold the entitlement**; the author marks it "Likely" and has no CPU number to compare — [Murmur PR #207](https://github.com/theaakashb/Murmur/pull/207) [community, single run]. This does not override Apple's documented requirement.
- Other projects fall back to CPU when the ANE is refused — [Murmur #207](https://github.com/theaakashb/Murmur/pull/207), [ozen #771](https://github.com/arbelonson-source/ozen/pull/771).
- Conflict on signing: one project says free Apple IDs cannot sign the background-inference entitlement ([ozen #771](https://github.com/arbelonson-source/ozen/pull/771)); an index lists it as not gated ([johnhaney.com](https://www.johnhaney.com/blog/apple-restricted-entitlements/)). One paid-account archive signed with it successfully ([Murmur #211](https://github.com/theaakashb/Murmur/pull/211)).
- Cactus says it chose single-core CPU decode partly to reduce OS throttling of background inference [vendor] — [Cactus](https://www.cactuscompute.com/blog/lfm2-5-350m).
- XCUITest: during a UI test the `-Runner.app` stays in the background while the app under test is in front, and one report shows jetsam killing the runner about 30 s in — [x86sim #48](https://github.com/x86sim/x86sim/issues/48) [community].

### Inferences
- MLX Swift (Metal only for practical speed) and Metal backends of llama.cpp / LiteRT-LM should be assumed **not to work** while another app is frontmost on iPhone. llama.cpp with Metal fully disabled, LiteRT-LM CPU, Cactus CPU and Core ML/Core AI restricted to CPU should work; Core AI / Core ML / LiteRT-LM ANE builds should work with the entitlement.
- ANE is the best background path on paper (Gemma 4 E2B: foreground 3,190 pp / 46.7 tg). Background rate may be lower; it is unmeasured.
- CPU fallback (532 pp / 25 tg on 17 Pro foreground) gives 4 to 9 s per step, possibly worse under background scheduling (efficiency cores).
- An XCUITest runner is a background process, so the same GPU/ANE restrictions probably apply to it. Test this on the device before building on it.

### Gaps
- **Most important unknown:** actual LLM tokens/s on ANE and CPU while the app is backgrounded on iPhone 17 Pro with iOS 27. Needs a one-day device spike.
- No authoritative information on Metal/ANE access or memory limit inside an XCUITest runner process.
- CPU usage limits for long background tasks (watchdog/energy kills) were not researched.

## Q6. Accuracy gap: small on-device versus large models on multi-step phone tasks

### Takeaway
The best 2B vision GUI agent reports 68% on AndroidWorld and 31% on MobileWorld, against 98% and 82% for the best large systems. Untuned small models are far worse (12%), and on realistic multi-app tasks even the best large model solves only about 10%.

### Cited Findings
- Best reported: AndroidWorld 98.0%, MobileWorld 82.1% — [PhoneBench, Table 1](https://arxiv.org/html/2611.41383).
- PhoneBench-Hard (178 multi-app tasks): best model GLM-5.3-Flash 10.5%; UI-Venus-2-9B 8.4%; Qwen3.8-27B 8.1%; GUI-Owl-1.5-32B 1 success in 532 tries. Qwen3.5-9B: 36.3 → 64.1 AndroidWorld and 8.0 → 44.0 MobileWorld after fine-tuning on ~3.3K trajectories — [PhoneBench](https://arxiv.org/html/2611.41383).
- The same paper's audit: 32% of MobileWorld GUI tasks and 14% of audited AndroidWorld tasks accept a wrong end state — [PhoneBench](https://arxiv.org/html/2611.41383).
- 2B vs large, same report: GUI-Owl-1.5-2B 67.9 AndroidWorld / 31.3 MobileWorld; 8B-Thinking 71.6; MAI-UI-235B 76.7 / 41.7 — [Mobile-Agent-v3.5](https://arxiv.org/html/2602.16855).
- MAI-UI scales 2B 49.1 → 8B 70.7 → 32B 73.3 on AndroidWorld — [MAI-UI](https://arxiv.org/html/2512.22047).
- Fully on-device system on a phone (MobileExplorer): 50.9% AndroidWorld (59/116) — [paper](https://arxiv.org/html/2605.26546).
- DroidPrefill (Nov 2026, Android NPUs): constraining the model to choose among compiled candidate actions instead of free generation cut per-step latency up to 85% and raised success up to 24.6% — [paper](https://arxiv.org/html/2611.20772). Its measurement: Qwen3-4B on llama.cpp Q4_0 (Android) 897.7 pp / 19.6 tg.
- Old text/accessibility-tree baseline: GPT-4 Turbo agent 30.6% on AndroidWorld vs 80% for humans — [AndroidWorld paper](https://arxiv.org/pdf/2405.14573).
- One iOS benchmark reports smaller models (GPT-5.4 Mini, Qwen3.5-35B-A3B) do not benefit from added accessibility-tree input — [iOSWorld](https://arxiv.org/pdf/2606.09764) (from search summary).

### Inferences
- A local 2B agent can plausibly handle short, single-app, familiar tasks (open, toggle, type, search). It will fail often on long or cross-app tasks. With per-step accuracy p, task success over n steps is roughly p^n: 95% per step over 10 steps is about 60%.
- Design levers that help a small model: compact candidate-list output (pick element ID), grammar/JSON-constrained decoding, fine-tuning on own trajectories, recorded macros, and escalation to a larger model on failure.

### Gaps
- No published success rate for a ≤4B **text-only accessibility-tree** agent on AndroidWorld or MobileWorld.
- No **iOS** benchmark result for any on-device model; all numbers above are Android (except the iOSWorld note, which uses large/cloud models).
- Scores come from different harnesses and are mostly vendor-reported; they are not strictly comparable.
