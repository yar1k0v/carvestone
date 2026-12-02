---
name: stone-code
description: Finds where code is and reads only the lines that matter, in two steps instead of a grep loop - one grouped stone find for every part of the question, then one batch of ranged reads. Use when the repo has a stone/ folder and the task is to locate, understand or change code - "where is X", "how does X work", "what calls X", "what breaks if I change X", or before editing a file you have not read. Not for questions the project's docs answer (stone-context), taking or finishing a task (stone-task), or plain text stone does not index such as log messages (grep).
metadata:
  type: workflow
---

# Stone code

`{stone} find` says where each piece of code is: file, first and last line, kind, signature, what implements it and what uses it. Grep gives a line and not where the function ends, so it leads to whole-file reads. This skill gets every place in one grouped call and reads only those lines in the next step.

## Steps

Work through the steps in order and keep a checklist of them. A step that cannot be done is reported, not skipped.

1. **Split the question into parts, before any call.** Write the parts down. The usual ones: the entry point, the core logic, where state is kept and changed, the config, the wiring or registration, and the callers or consumers. Done when each part of the question is on the list.
2. **Give each part a query.** A known name: the name. A behaviour: the nouns the code would use ("trip closure job", not "where is a trip closed"), plus one second wording. A config value: both spellings, `"Section:Key"` and `Section__Key`. "Who starts or wires X": the name with `--callers`. Done when every part has its query.
3. **Send all of them in one call.** `{stone} find <first query> --or "<second>" --or "<third>" ...`; each `--or` is answered in turn in the same output. Done when one call has gone out with every query.
4. **Read every range in one step.** Each definition and each entry under "the closest code" has `path:first-last`. Read those ranges, and only those, all at once: several reads in one step, never one read per turn. A type too long to read lists what it declares with line ranges under "declares": read the members you need. For a file the answer names without ranges, run `{stone} code outline <file>` in this same step. Done when every part has been read from a range stone gave.
5. **One follow-up round at most, also grouped.** If a part is still missing, repeat steps 2 to 4 once with the names the first answer showed. Done when the answer is complete, or two rounds found nothing and that is reported.

## Example

Question: "how does a new order reach the billing service?". Parts and queries: who produces it (`order created event`, second wording `publish order`), the topic name in config (`"Orders:Topic"` and `Orders__Topic`), the consumer (`order consumer`), the filter (`billable order filter`), the outgoing call (`billing client` with `--callers`).

One call:

`{stone} find order created event --or "publish order" --or "Orders:Topic" --or Orders__Topic --or "order consumer" --or "billable order filter" --or "billing client" --callers`

One read step: the six or seven ranges the answer named, read together, plus an outline of the config file. Two steps for a question that crosses services.

## Scripts

A harness that runs a script per step can do steps 3 and 4 in one script. With `--json` each query answers with `query`, `code`, `items` and `ranges`; `ranges` is the list to read: `path`, `lines` (first and last), `symbol`, `kind`, and `from` (`definition` or `closest`). Several queries print an array, one object per query.

JavaScript, for a harness with a shell call and a file reader (the names of those two calls are the harness's own):

```js
const out = JSON.parse(await shell('{stone} find "order consumer" --or "billing client" --callers --json'));
const answers = Array.isArray(out) ? out : [out];
const read = [];
for (const answer of answers) {
  for (const range of answer.ranges) {
    const [first, last] = range.lines;
    if (last - first > 80) continue; // long: take its members from "declares" or an outline
    read.push(range.path + ':' + first + '-' + last + '\n' + await readLines(range.path, first, last));
  }
}
return { answers, read };
```

Shell, for a harness with bash only:

```bash
{stone} find "order consumer" --or "billing client" --callers > find.txt; cat find.txt
grep -oE '[A-Za-z0-9_./-]+:[0-9]+-[0-9]+' find.txt | sort -u | while IFS=: read -r path range; do
  first=${range%-*}; last=${range#*-}
  [ $((last - first)) -le 80 ] && { echo "== $path:$range"; sed -n "${first},${last}p" "$path"; }
done
```

## Stop and ask

- Two rounds found nothing: say which queries were tried and ask before falling back to grep.
- The code and a doc that stone returned disagree: report both with file, lines and id, and ask which is right.

## Gotchas

- One find per turn is the costly habit: a question with five parts then takes five turns. Group them with `--or`.
- Do not reword one topic turn after turn. Send two wordings at once, then switch to a name the answer showed.
- Do not guess the spellings of a config key one at a time: send `"Section:Key"` and `Section__Key` together.
- A read of lines 1 to 180 of a 177-line file is a whole-file read. Read the ranges stone named, or `{stone} code outline <file>` to pick them.
- "call" means something with this name is called here: the read of the range confirms it.
- Use grep only for text stone does not index, such as log messages and values inside config files, and say that you did.

## Done when

- Every file read was a range that stone named, or an outline.
- The answer gives file and lines for each part.

## Reply

The answer first; then one line per part with file and lines; then one line naming what stone did not find, if anything.
