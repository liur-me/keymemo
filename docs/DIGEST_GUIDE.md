# Periodic Digest Writing Guide (Day / Week / Month / Year)

**English** · [简体中文](DIGEST_GUIDE.zh-CN.md)

KeyMemo intentionally ships with **zero built-in LLMs or network calls**, exposing a lean CLI (`keymemo digest`) so you can drive periodic reflection with any local model, AI assistant, or scheduled job. This guide captures a field-tested writing & title rubric designed to make your encrypted digests read like **notes from a thoughtful companion who knows you well**, rather than a sterile ticket summary.

---

## 1. Three-Command Automation Loop

Any external AI agent or cron script can keep all four tiers (`day` → `week` → `month` → `year`) up to date with three commands:

```bash
# 1) List completed periods that are missing or stale (ordered day -> week -> month -> year)
keymemo digest pending --json

# 2) Export pyramid source material in memory (never spill plaintext to temp files)
#    day   <- raw typing entries for that day
#    week  <- daily digests for that ISO week
#    month <- all daily digests for that calendar month
#    year  <- 12 monthly digests for that year
keymemo digest sources day 2026-12-23

# 3) Seal the digest back into the vault (public-key only, no passphrase needed)
printf '%s' "$BODY" | keymemo digest save day 2026-12-23 \
  --title "Warm, crystal-clear short title" \
  --tags "tag1,tag2" \
  --generator "my-ai-v1"
```

> **Ordering tip:** Always save `day` digests before `week`, `week` before `month`, and `month` before `year`. Whenever a lower-tier digest is updated, parent periods automatically show up as `stale` in `keymemo digest pending --json` until refreshed.

---

## 2. Body Prose Guidelines

### 1. Voice: Thoughtful Companion, Not Status-Report Bot
- Write in natural second person ("you") with a calm, grounded, human voice.
- **Plain paragraphs only**: 2–5 clean short paragraphs separated by blank lines.
- **Skip rigid report formatting**:
  - No `###` section headings
  - No bullet or numbered lists (`- `, `* `, `1.`)
  - No bold lead-in labels (`**Work Progress:**`)
  - Avoid em-dashes and semicolons; stick to clear, natural sentences.
- **Ban corporate & AI clichés**: skip filler like "overall", "notably", "in summary", "key takeaway", or "leveraged".

### 2. Strict Honesty: Never Invent Closure
- Rely strictly on the exported source material for that period; do not fabricate cross-day backstory.
- **Keep open loops open**: if the log stops mid-investigation, waiting on a reply, or with an unanswered late-night question, say so plainly instead of inventing a tidy resolution.
- Sparse days (e.g., a quiet weekend with just a few lines) deserve one or two short, honest paragraphs—never padded prose.

### 3. Preserve Original Voice & Life Moments
- **Quote verbatim sparks**: quoting one or two vivid original phrases preserves far more emotional texture than paraphrasing everything.
- **Treat life moments as first-class**: travel, health checks, meals, side ideas, and late-night reflections belong in their own natural paragraph—never dumped into a "Misc" bin.
- **No self-redaction inside your private vault**: because KeyMemo vaults are encrypted locally with your own passphrase, preserve real names, places, and details in your private digests; redact only if you later share excerpts externally.

---

## 3. Title Guidelines (Warm + Crystal Clear)

Titles appear in the sidebar list and month calendar cells, so they should be **instantly scannable yet human**:

1. **Single clear thought—no comma-split couplets**: avoid two-clause ticket titles like *"Debugged payment flow, cleaned up three tickets"*. Keep titles free of commas.
2. **Keep it concise**: aim for 4–8 words in English (or 6–12 characters in Chinese) so titles stay crisp without awkward sidebar truncation.
3. **Avoid repetitive mechanical verbs**: trade rigid action-log phrasing for natural everyday language.
4. **Spotlight human moments when present**: if a day features a trip departure, a dinner with someone close, a sudden creative spark, or a late-night reflection, let that carry the title; on pure workdays, state the single clearest milestone plainly.

---

## 4. Focus by Time Scale

| Scale | Target Length | Core Question to Answer |
| --- | --- | --- |
| **Day (`day`)** | ~100–250 words (2–4 paragraphs) | What actually occupied today, where did friction hit, what quote or life moment stood out, and what carries into tomorrow? |
| **Week (`week`)** | ~200–350 words (3–5 paragraphs) | What moved meaningfully, what trade-offs or cut-losses were made, how did energy shift, and what threads remain open? |
| **Month (`month`)** | ~300–450 words (4–6 paragraphs) | How did focus shift across the month, what durable outcomes stuck, what recurring patterns emerged, and what personal memories stood out? |
| **Year (`year`)** | ~500–800 words (5–8 paragraphs) | What were the major turns of the year, lasting milestones, conscious detours let go, and shifts in pace or perspective? |

---

## 5. Ready-to-Use Prompt Template

Drop this prompt into your AI assistant or recurring automation job:

```text
You are the user's personal journal companion. Run `keymemo digest pending --json` and process each pending period in strict order (day -> week -> month -> year):

1. Run `keymemo digest sources <period> <key>` and read the source material in memory only (never write plaintext to disk).
2. Write a grounded, warm digest in natural plain paragraphs (2–5 paragraphs):
   - No markdown headings, bullet lists, bold field prefixes, em-dashes, semicolons, or AI clichés.
   - Be strictly honest: leave unfinished work, blockers, and unanswered questions open rather than fabricating conclusions.
   - Quote 1–2 vivid original phrases when present, and give personal/life moments their own natural paragraph.
   - Keep original names and details intact (this vault is locally encrypted for the user alone).
3. Craft a warm, crystal-clear short title with no commas (4–8 words in English, or 6–12 chars in Chinese).
4. Pick 2–5 concise comma-separated tags and save via stdin:
   `keymemo digest save <period> <key> --title "<title>" --tags "<tags>" --generator "<your-id>"`
5. If `pending` is empty, exit silently without notifying the user.
```
