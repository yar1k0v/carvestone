---
name: stone-code
description: Finds where code is and reads only the lines that matter, in two steps instead of a grep loop - one grouped stone find for every part of the question, then one batch of ranged reads. Use when the repo has a stone/ folder and the task is to locate, understand or change code - "where is X", "how does X work", "what calls X", "what breaks if I change X", or before editing a file you have not read. Not for questions the project's docs answer (stone-context), taking or finishing a task (stone-task), or plain text stone does not index such as log messages (grep).
metadata:
  type: workflow
---

# Stone code

The target is two turns: one call that finds and reads, then the answer. A third turn is the exception, taken only when a part of the answer is still missing.

`{stone} find` says where each piece of code is: file, first and last line, kind, signature, what implements it, what uses it and what it calls. Grep gives a line and not where the function ends, so a grep search must be followed by a look before a read. Stone gives the range, so finding and reading fit in one call.

## Steps

Work through the steps in order and keep a checklist of them. A step that cannot be done is reported, not skipped.

1. **Split the question into parts, before any call.** Write the parts down. The usual ones: the entry point, the core logic, where state is kept and changed, the config, the wiring or registration, and the callers or consumers. Done when each part of the question is on the list.
2. **Give each part a query.** A known name: the name. A behaviour: the nouns the code would use ("trip closure job", not "where is a trip closed"), plus one second wording. A config value: both spellings, `Section:Key` and `Section__Key`. A framework call that wires something (`UseAuthentication`): its name; its calls are the answer. Done when every part has its query.
3. **Send all of them in one call, and ask for the source.** One quoted argument with `;` between the queries: `{stone} find "<first>; <second>; <third>" --read`. The answer gives, for each query, the places (file, first and last line, what uses them). Each place also lists what it calls, so the next hop is already in the answer. With `--read` a "source" section follows: the numbered lines of each definition, the lines around each call, the callees named like the query, and the best closest place of each query, under one size limit; what did not fit is listed on its last line as ranges to read. Add `--callers` when the question is about who starts or wires something; it applies to every query. Done when one call has gone out with every query.
4. **Read what is left in one step.** Only places too long to print are left: a long type lists what it declares with line ranges under "declares". Read the ranges you still need, all at once: several reads in one step, never one read per turn. For a file named without ranges, `{stone} code outline <file>` in this same step. Done when every part has been read from a range stone gave.
5. **One follow-up round at most, also grouped.** If a part is still missing, repeat steps 2 to 4 once with the names the first answer showed. Done when the answer is complete, or two rounds found nothing and that is reported.

## Example

Question: "how does a new order reach the billing service?". Parts and queries: who produces it (`order created event`, second wording `publish order`), the topic name in config (`Orders:Topic` and `Orders__Topic`), the consumer (`order consumer`), the filter (`billable order filter`), the outgoing call (`billing client`).

One call:

`{stone} find "order created event; publish order; Orders:Topic; Orders__Topic; order consumer; billable order filter; billing client" --callers --read`

It returns the seven answers with the source of the short functions. One more step reads the two long ranges it named. Two steps for a question that crosses services.

## Scripts

Where the harness runs a script per turn, one script does the finding and the reading with no turn between them: `{stone} find "<first>; <second>" --json` answers each query with `query`, `code`, `items` and `ranges`. `ranges` is every place to read: `path`, `lines` (first and last), `symbol`, `kind`, and `from` (`definition`, `closest`, `callee`, `call`, `reference` or `config`). Several queries print an array, one object per query. The script runs the find, reads each range (a few lines either side of a `call`, `reference` or `config` line), and returns only those lines with their paths. Never return the JSON to look at it first: that is the turn this saves.

## Stop and ask

- Two rounds found nothing: say which queries were tried and ask before falling back to grep.
- The code and a doc that stone returned disagree: report both with file, lines and id, and ask which is right.

## Gotchas

- One find per turn is the costly habit: a question with five parts then takes five turns. Put them in one argument with `;` between them.
- Do not reword one topic turn after turn. Send two wordings at once, then switch to a name the answer showed.
- Do not guess the spellings of a config key one at a time: send `Section:Key` and `Section__Key` in the same call.
- A read of lines 1 to 180 of a 177-line file is a whole-file read. Read the ranges stone named, or `{stone} code outline <file>` to pick them.
- "call" means something with this name is called here: the read of the range confirms it.
- Use grep only for text stone does not index, such as log messages and values inside config files, and say that you did.

## Done when

- Every file read was a range that stone named, or an outline.
- The answer gives file and lines for each part.

## Reply

The answer first; then one line per part with file and lines; then one line naming what stone did not find, if anything.
