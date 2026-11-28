# Gears

This is an experimental successor to my beloved Geary project that was never ported to GTK4, rethinking how email clients should look and feel like using with an emphasis on modern tooling, respect for the Gnome HIG and most important, focus on ease of use.


## Code structure

UI, utitlies and storage should sit in separate, file sizes should not exceed 200 lines unless unavoidable, respect separation of concerns.

Add decent spacing to separate parts of functions or struct ... that do different things.


## Source control

Commits should be incremental changes that are easy to review. Agents are not allowed to commit changes before being reviewed by a human. Attribution is not allowed as indicating so is free advertising to AI companies (this is inherently evil), as such, commits messages must be prefixed with `evil-` as in `evil-feat(email): ...`, messages should be human readable and verb/action based. 50 characters target for the message (excluding the prefix section) and 72 character width for the description. 

Worktrees go under ./.worktrees/<feat-with-dashes> and rebase main before merging.

## Documentation

Leave useful explanations of what functions, variables and blocks do including context. eg. Do add comments that indicate contextual behaviour on a variable without stating what it does. Add TODO, FIXME, NOTE, WARN etc on comments that explain contextual info.

## Test Data

Use only the faker library to generate content in loops using `generate_sample_...` functions.
