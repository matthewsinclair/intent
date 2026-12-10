#!/usr/bin/env bash
#
# search-request.bash: read one search for one name out of a hook's payload
#
# ONE READING OF A SEARCH, SHARED BY THE HOOKS THAT ANSWER ONE. The PostToolUse
# hook `post-tool-symbol-context.sh` adds the index's answer after a grep for a
# name, and the PreToolUse hook `pre-tool-index-first.sh` names the index
# question before one. Both must agree on what a search for one name is, so the
# recogniser and its declines live here, once.
#
# NOT A HOOK, AND THE EXTENSION IS WHY. Every `*.sh` in this directory is a hook
# that `intent claude hook <name>` can run. This file is sourced by hooks, so it
# carries `.bash`, as `index-freshness.bash` does.
#
# Sourced, never executed:
#   . "${BASH_SOURCE[0]%/*}/search-request.bash"
#
# search_request <payload> [names] reads a Grep or Bash tool payload. It
# returns 0 and sets five globals when the payload is one search for one name
# that reads a file in the project, and returns 1 for every other payload.
# With `names`, it also reads one search for several names: each pattern, and
# each alternative in a pattern, must be one identifier. The alternation is
# `\|` in a basic regex and `|` in an extended one, so the tool and its flags
# decide it (`pattern_names`).
#
#   symbol        the first identifier that the search looks for
#   search_names  each identifier that the search looks for, once, in order
#   project_dir   the project, from CLAUDE_PROJECT_DIR or the working directory
#   project_root  project_dir as an absolute path with no `.` or `..`
#   search_reach  each path in the project that the search reads, relative to
#                 project_root, with "" for the whole project
#
# **WHAT IT DECLINES, each a way the answer could be about a name nobody asked
# for.**
#
#   1. A PATTERN THAT IS NOT SYMBOL-SHAPED. grep's job is literal and regex
#      text; the index answers about NAMES. One identifier, bare or wrapped in
#      word anchors, and nothing else. A Bash command counts only when it runs
#      ONE search with ONE pattern: several searches, several patterns, a
#      pattern file, or a command built by substitution are declined, because
#      the question is no longer one name. In the `names` mode, several
#      patterns, or one with alternatives, are read as names when each part is
#      one identifier, and one part that is not declines the whole search.
#   2. A SEARCH THAT READS NO FILE IN THE PROJECT. A search that a pipe feeds
#      reads the output of a command. A search of paths outside the project
#      reads files that the project's index does not hold. Each path that the
#      search names is read from the payload's `cwd`, after each `cd` and
#      `git -C` before the search, and one path inside the project is enough. A
#      search that names no path reads the directory that it runs in. The check
#      reads only the words of the paths, so it follows no link.
#   3. A SEARCH OF FILES THAT HOLD NO SYMBOL OF THE NAME (I2f02b16). A grep of a
#      log, of prose, or of a file that the index does not hold, eg a
#      git-ignored script, looks for a word. The index's answer about the name
#      elsewhere in the project is not related to it. `search_reach_names`
#      asks the index about the files that the search reads, and each hook
#      calls it after `search_request`, because it runs `intent`. A type
#      filter (rg's `-t` and `--type`, the Grep tool's `type`) narrows those
#      files as its globs do. `type_globs` reads the globs from
#      `rg --type-list`, and a type that it cannot read declines the search.
#
# WHY BASH TOO. Measured across this project's session transcripts on
# 2026-09-16: 3 Grep tool calls against 520 `git grep`s run through Bash and
# thousands of plain `grep` and `rg` commands. A hook that reads only the Grep
# tool almost never runs.

# bash_search <command>: read the one search that a Bash command runs, or
# return 1. It sets these globals, so call it in this shell, never in a
# command substitution:
#
#   search_patterns each pattern that the search gives, in order
#   search_flavour  how the tool reads a pattern: basic, extended or fixed
#   search_piped    1 when a `|` feeds the search, else 0
#   search_dir      the directory that the search runs in, from each `cd`
#                   before it and git's `-C`, as the command writes it, or ""
#                   for the directory that the command starts in
#   search_paths    the path operands after the pattern, as the command
#                   writes them
#   search_globs    each include glob that narrows the files that the search
#                   reads: grep's `--include`, and rg's `-g`, `--glob` and
#                   `--iglob` that do not start with `!`
#   search_types    each file type that narrows the files that the search
#                   reads: rg's `-t` and `--type`, as the command writes them
#
# **A RECOGNISER, NOT A SHELL PARSER, AND IT FAILS CLOSED.** It splits words on
# quotes and backslashes and commands on `|`, `;`, `&`, `(`, `)` and newlines,
# and anything it does not follow is declined rather than guessed at: a command
# substitution, a process substitution, a pattern file, a `cd` to a variable.
# The worst a wrong reading can cost is an answer about a name nobody asked
# for, so every doubt resolves to silence.
# The longest Bash command the recogniser will read. See (b) below.
SEARCH_COMMAND_MAX_BYTES=512

# move_dir <dir> <to>: print the directory that `cd <to>` gives from <dir>,
# where <dir> is "" for the directory that the command starts in. Return 1 for
# a move that the recogniser does not follow: no directory, an option or a
# variable.
move_dir() {
  # shellcheck disable=SC2088 # the pattern matches a literal `~`, and resolve_path expands it
  case "$2" in
    '' | -* | *'$'*) return 1 ;;
    /* | '~' | '~/'*) printf '%s' "$2" ;;
    *) printf '%s' "${1:+$1/}$2" ;;
  esac
}

# The case patterns below match a literal backslash and a literal `$(`, which
# is what shellcheck's two info notes misread as mistakes.
# shellcheck disable=SC1003,SC2016
bash_search() {
  local cmd="$1" sep psep nl tab n i c q w have redir
  search_patterns=(); search_flavour=basic
  search_piped=0; search_dir=""; search_paths=(); search_globs=(); search_types=()
  # **TWO DECLINES BEFORE THE WALK, BECAUSE THE WALK IS QUADRATIC AND THIS RUNS
  # ON EVERY BASH CALL** (vc, measured 2026-09-17). `${cmd:$i:1}` re-scans from
  # the start, so a 6 KB command with no search in it took 0.75 s under
  # Homebrew bash and 3.7 s under /bin/bash 3.2, and 30 KB took 9.2 s, past the
  # hook's timeout. A commit message written through a heredoc is that size.
  # (a) No grep-family word at all: a cheap superset, and the walk still decides.
  case "$cmd" in
    *grep* | *rg*) ;;
    *) return 1 ;;
  esac
  # (b) One search for one symbol is a short command. Longer is declined unread.
  [ "${#cmd}" -le "$SEARCH_COMMAND_MAX_BYTES" ] || return 1
  sep="$(printf '\036')"
  psep="$(printf '\037')"
  # `$'...'` and not `$(printf ...)`: a command substitution drops a trailing
  # newline, so a newline read that way is an empty string.
  nl=$'\n'
  tab=$'\t'
  case "$cmd" in
    *'$('* | *'`'* | *'<('* | *'>('*) return 1 ;;
  esac
  local words=()
  n=${#cmd}; i=0; q=""; w=""; have=0; redir=0
  while [ "$i" -lt "$n" ]; do
    c="${cmd:$i:1}"
    if [ -n "$q" ]; then
      if [ "$c" = "$q" ]; then
        q=""
      elif [ "$q" = '"' ] && [ "$c" = '\' ]; then
        # In double quotes a backslash escapes only $ ` " \, so `\b` stays `\b`.
        case "${cmd:$((i + 1)):1}" in
          '$' | '`' | '"' | '\') i=$((i + 1)); w="$w${cmd:$i:1}" ;;
          *) w="$w$c" ;;
        esac
      else
        w="$w$c"
      fi
    else
      case "$c" in
        "'" | '"') q="$c"; have=1 ;;
        '\') i=$((i + 1)); w="$w${cmd:$i:1}"; have=1 ;;
        '>' | '<') w=""; have=0; redir=1 ;;
        ' ' | "$tab" | '|' | ';' | '&' | '(' | ')' | "$nl")
          if [ "$redir" = 1 ] && [ "$c" = '&' ]; then
            w="$w$c"; have=1
          else
            if [ "$have" = 1 ]; then
              [ "$redir" = 1 ] || words+=("$w")
              redir=0
            fi
            w=""; have=0
            case "$c" in
              ' ' | "$tab") ;;
              '|')
                # `||` runs the next command when this one fails. `|` and `|&`
                # feed the next command this one's output.
                case "${cmd:$((i + 1)):1}" in
                  '|') i=$((i + 1)); words+=("$sep") ;;
                  '&') i=$((i + 1)); words+=("$psep") ;;
                  *) words+=("$psep") ;;
                esac
                ;;
              *) words+=("$sep") ;;
            esac
          fi
          ;;
        *) w="$w$c"; have=1 ;;
      esac
    fi
    i=$((i + 1))
  done
  [ -n "$q" ] && return 1
  if [ "$have" = 1 ] && [ "$redir" != 1 ]; then words+=("$w"); fi
  words+=("$sep")

  local searches=0 start=1 tool="" k word
  local args=()
  for word in "${words[@]}"; do
    if [ "$word" = "$sep" ] || [ "$word" = "$psep" ]; then
      start=1
      continue
    fi
    if [ "$start" = 1 ]; then
      # The command word, past `VAR=value` prefixes and the `command` builtin.
      case "$word" in
        [A-Za-z_]*=* | command) continue ;;
      esac
      start=0
      case "$word" in
        grep | egrep | fgrep | rg) tool="$word" ;;
        git) tool="git" ;;
        *) tool="" ;;
      esac
      [ -n "$tool" ] && searches=$((searches + 1))
    fi
  done
  [ "$searches" -eq 1 ] || return 1

  # Re-walk to find that one search's words, now that there is exactly one. A
  # `cd` before it moves the directory that it runs in, and a `|` before it
  # feeds it.
  local fed=0 dir="" command_word=""
  args=(); tool=""; start=1
  for word in "${words[@]}"; do
    if [ "$word" = "$sep" ] || [ "$word" = "$psep" ]; then
      [ -n "$tool" ] && break
      # A `cd` with no directory goes home, which the recogniser does not follow.
      [ "$command_word" = cd ] && return 1
      fed=0
      [ "$word" = "$psep" ] && fed=1
      command_word=""
      start=1
      continue
    fi
    if [ "$start" = 1 ]; then
      case "$word" in [A-Za-z_]*=* | command) continue ;; esac
      start=0
      command_word="$word"
      case "$word" in
        grep | egrep | fgrep | rg | git) tool="$word"; search_piped="$fed" ;;
      esac
      continue
    fi
    if [ -n "$tool" ]; then
      args+=("$word")
    elif [ "$command_word" = cd ]; then
      dir="$(move_dir "$dir" "$word")" || return 1
      command_word=""
    fi
  done

  if [ "$tool" = git ]; then
    # `git [-C dir | -c k=v | --flag]... grep ...`. `-C` moves the directory
    # that git runs in, as a `cd` does.
    k=0
    while [ "$k" -lt "${#args[@]}" ]; do
      case "${args[$k]}" in
        grep) break ;;
        -C) dir="$(move_dir "$dir" "${args[$((k + 1))]:-}")" || return 1; k=$((k + 2)) ;;
        -c) k=$((k + 2)) ;;
        -*) k=$((k + 1)) ;;
        *) return 1 ;;
      esac
    done
    [ "$k" -lt "${#args[@]}" ] || return 1
    args=("${args[@]:$((k + 1))}")
  fi

  # Options that take a separate argument. `-r` is recursive to grep and
  # `--replace` to rg, so the table is per tool.
  local takes="ABCmefdD"
  [ "$tool" = rg ] && takes="ABCmefgtTjMr"
  local ended=0 a rest letter
  local positionals=()
  # What the tool reads a pattern as: rg and egrep read an extended regex,
  # fgrep fixed strings, and plain grep and git grep a basic regex until a flag
  # says otherwise. `pattern_names` splits on the alternation that the flavour
  # reads.
  search_flavour=basic
  case "$tool" in
    rg | egrep) search_flavour=extended ;;
    fgrep) search_flavour=fixed ;;
  esac
  k=0
  while [ "$k" -lt "${#args[@]}" ]; do
    a="${args[$k]}"
    k=$((k + 1))
    if [ "$ended" = 0 ]; then
      case "$a" in
        --) ended=1; continue ;;
        --regexp=*) search_patterns+=("${a#--regexp=}"); continue ;;
        --regexp) search_patterns+=("${args[$k]:-}"); k=$((k + 1)); continue ;;
        --extended-regexp | --perl-regexp | --pcre2) search_flavour=extended; continue ;;
        --fixed-strings) search_flavour=fixed; continue ;;
        --file | --file=*) return 1 ;;
        # An include glob narrows the files that the search reads. An rg glob
        # that starts with `!` excludes, so it narrows nothing that the gate
        # reads.
        --include=* | --glob=* | --iglob=*)
          case "${a#*=}" in '!'*) ;; *) search_globs+=("${a#*=}") ;; esac
          continue ;;
        --include | --glob | --iglob)
          case "${args[$k]:-}" in '!'* | '') ;; *) search_globs+=("${args[$k]}") ;; esac
          k=$((k + 1)); continue ;;
        # A file type narrows the files as its globs do. `--type-not` excludes,
        # so it narrows nothing that the gate reads.
        --type=*) search_types+=("${a#*=}"); continue ;;
        --type) search_types+=("${args[$k]:-}"); k=$((k + 1)); continue ;;
        --*=*) continue ;;
        --after-context | --before-context | --context | --max-count | --exclude | --exclude-dir | --type-not | --threads | --max-columns | --max-depth | --replace | --sort | --sortr | --encoding | --engine | --pre)
          k=$((k + 1)); continue ;;
        --*) continue ;;
        -?*)
          rest="${a#-}"
          while [ -n "$rest" ]; do
            letter="${rest:0:1}"
            rest="${rest:1}"
            case "$letter" in
              E | P) search_flavour=extended ;;
              F) search_flavour=fixed ;;
            esac
            case "$takes" in
              *"$letter"*)
                local value="$rest"
                if [ -z "$value" ]; then value="${args[$k]:-}"; k=$((k + 1)); fi
                case "$letter" in
                  e) search_patterns+=("$value") ;;
                  f) return 1 ;;
                  # `g` and `t` are in rg's table only, so these are rg's
                  # `-g` and `-t`.
                  g) case "$value" in '!'* | '') ;; *) search_globs+=("$value") ;; esac ;;
                  t) search_types+=("$value") ;;
                esac
                rest=""
                ;;
            esac
          done
          continue
          ;;
      esac
    fi
    positionals+=("$a")
  done
  # With no `-e`, the first operand is the pattern, and the rest are paths.
  if [ "${#search_patterns[@]}" -eq 0 ]; then
    [ "${#positionals[@]}" -gt 0 ] || return 1
    search_patterns=("${positionals[0]}")
    positionals=("${positionals[@]:1}")
  fi
  search_dir="$dir"
  # `${a[@]+...}` because bash 3.2 reads an empty array as unset under `set -u`.
  search_paths=(${positionals[@]+"${positionals[@]}"})
}

# resolve_path <dir> <path>: print <path> as an absolute path with no `.` or
# `..` in it, read from <dir> when it is relative. `~` is the user's home. It
# reads only the words of the path, so it follows no link.
resolve_path() {
  local path="$2" out="" part rest
  # shellcheck disable=SC2088 # the pattern matches a literal `~`, which this expands
  case "$path" in
    '~') path="${HOME:-}" ;;
    '~/'*) path="${HOME:-}/${path#\~/}" ;;
  esac
  case "$path" in
    /*) ;;
    *) path="$1/$path" ;;
  esac
  rest="$path/"
  while [ -n "$rest" ]; do
    part="${rest%%/*}"
    rest="${rest#*/}"
    case "$part" in
      '' | .) ;;
      ..) out="${out%/*}" ;;
      *) out="$out/$part" ;;
    esac
  done
  printf '%s' "${out:-/}"
}

# in_project <absolute path>: true when the path is the project or is in it.
in_project() {
  [ "$project_root" = / ] && return 0
  case "$1/" in
    "$project_root"/*) return 0 ;;
  esac
  return 1
}

# project_relative <absolute path in the project>: print it relative to
# project_root, or "" for the project itself.
project_relative() {
  local rel="${1#"$project_root"}"
  printf '%s' "${rel#/}"
}

# strip_anchors <text>: print <text> without one pair of word anchors, `\b`
# or `\<` and `\>`, at its ends. The anchors are how a careful caller greps for
# a symbol rather than a substring (vc, 2026-09-12).
strip_anchors() {
  local s="$1"
  s="${s#\\b}"; s="${s%\\b}"
  s="${s#\\<}"; s="${s%\\>}"
  printf '%s' "$s"
}

# is_name <text>: true when <text> is one identifier.
is_name() {
  case "$1" in
    [A-Za-z_]*) ;;
    *) return 1 ;;
  esac
  case "$1" in
    *[!A-Za-z0-9_]*) return 1 ;;
  esac
  return 0
}

# pattern_names <pattern> <flavour>: add each name that <pattern> searches for
# to the global `search_names`, or return 1 when a part of it is not a name.
# Under the `basic` flavour the alternation is `\|` and a group is `\(...\)`;
# under `extended` they are `|` and `(...)`; under `fixed` the pattern is one
# literal text, so it is a name only when it is one identifier. A `|` in a
# basic pattern, or a `\|` in an extended one, is a literal character, so the
# pattern is not names, and every doubt resolves to a decline.
pattern_names() {
  local p bar open close part
  p="$(strip_anchors "$1")"
  case "$2" in
    fixed) is_name "$p" || return 1; search_names+=("$p"); return 0 ;;
    extended) bar='|'; open='('; close=')' ;;
    *) bar='\|'; open='\('; close='\)' ;;
  esac
  case "$p" in
    "$open"*"$close") p="${p#"$open"}"; p="${p%"$close"}" ;;
  esac
  p="$p$bar"
  while [ -n "$p" ]; do
    part="${p%%"$bar"*}"
    p="${p#*"$bar"}"
    part="$(strip_anchors "$part")"
    is_name "$part" || return 1
    search_names+=("$part")
  done
  return 0
}

# search_request <payload> [names]: see the head of this file.
search_request() {
  local payload="$1" mode="${2:-one}" tool_name grep_path grep_glob grep_type command start_dir run_dir search_path abs type globs glob
  local patterns=() p n seen
  symbol=""; search_names=(); project_dir=""; project_root=""; search_reach=()
  search_dir=""
  search_paths=()
  search_globs=()
  search_types=()
  search_flavour=basic
  tool_name="$(printf '%s' "$payload" | jq -r '.tool_name // empty' 2>/dev/null || true)"
  case "$tool_name" in
    Grep)
      p="$(printf '%s' "$payload" | jq -r '.tool_input.pattern // empty' 2>/dev/null || true)"
      [ -n "$p" ] && patterns=("$p")
      # The Grep tool searches with ripgrep, which reads an extended regex.
      search_flavour=extended
      grep_path="$(printf '%s' "$payload" | jq -r '.tool_input.path // empty' 2>/dev/null || true)"
      [ -n "$grep_path" ] && search_paths=("$grep_path")
      grep_glob="$(printf '%s' "$payload" | jq -r '.tool_input.glob // empty' 2>/dev/null || true)"
      [ -n "$grep_glob" ] && search_globs=("$grep_glob")
      grep_type="$(printf '%s' "$payload" | jq -r '.tool_input.type // empty' 2>/dev/null || true)"
      [ -n "$grep_type" ] && search_types=("$grep_type")
      ;;
    Bash)
      command="$(printf '%s' "$payload" | jq -r '.tool_input.command // empty' 2>/dev/null || true)"
      bash_search "$command" || return 1
      # Decline 2: a search that a pipe feeds reads the output of a command.
      [ "$search_piped" = 1 ] && return 1
      patterns=(${search_patterns[@]+"${search_patterns[@]}"})
      ;;
    *) return 1 ;;
  esac
  [ "${#patterns[@]}" -gt 0 ] || return 1

  # Decline 1: ONE IDENTIFIER, BARE OR IN WORD ANCHORS. In the `names` mode,
  # each pattern and each alternative in it must be one identifier, so a search
  # for several names is read as those names, and one part that is not a name
  # declines the whole search.
  if [ "$mode" = names ]; then
    for p in "${patterns[@]}"; do
      pattern_names "$p" "$search_flavour" || { search_names=(); return 1; }
    done
  else
    [ "${#patterns[@]}" -eq 1 ] || return 1
    p="$(strip_anchors "${patterns[0]}")"
    is_name "$p" || return 1
    search_names=("$p")
  fi
  # One copy of each name, in the order the search gives them.
  seen=" "
  patterns=()
  for n in "${search_names[@]}"; do
    case "$seen" in *" $n "*) continue ;; esac
    seen="$seen$n "
    patterns+=("$n")
  done
  search_names=("${patterns[@]}")
  symbol="${search_names[0]}"

  # Decline 3's reach: each file type adds its globs. A type that `type_globs`
  # cannot read leaves a reach that this reader cannot follow. `${a[@]+...}`
  # because bash 3.2 reads an empty array as unset under `set -u`.
  for type in ${search_types[@]+"${search_types[@]}"}; do
    globs="$(type_globs "$type")" || { symbol=""; search_names=(); return 1; }
    while IFS= read -r glob; do
      [ -n "$glob" ] && search_globs+=("$glob")
    done <<<"$globs"
  done

  project_dir="${CLAUDE_PROJECT_DIR:-$PWD}"
  [ -d "$project_dir" ] || return 1
  project_root="$(resolve_path / "$project_dir")"

  # Decline 2: the search must read a file in the project. The recogniser does
  # not read a path with a variable in it, so such a path counts as outside.
  start_dir="$(printf '%s' "$payload" | jq -r '.cwd // empty' 2>/dev/null || true)"
  case "$start_dir" in
    /*) ;;
    *) start_dir="$project_root" ;;
  esac
  run_dir="$(resolve_path "$start_dir" "${search_dir:-.}")"
  search_reach=()
  if [ "${#search_paths[@]}" -eq 0 ]; then
    in_project "$run_dir" && search_reach+=("$(project_relative "$run_dir")")
  else
    for search_path in "${search_paths[@]}"; do
      case "$search_path" in *'$'*) continue ;; esac
      abs="$(resolve_path "$run_dir" "$search_path")"
      in_project "$abs" && search_reach+=("$(project_relative "$abs")")
    done
  fi
  [ "${#search_reach[@]}" -gt 0 ] || return 1
  return 0
}

# search_reach_names [name]: return 0 when the index holds the name, `symbol`
# when none is given, as a definition or a reference, in a file that the
# search reads, else 1. This is decline 3 at the head of this file. Call it
# after search_request has returned 0. It runs `intent`, so search_request
# stays a reading of words.
#
# ONE QUESTION FOR EACH PATH THAT THE SEARCH READS, AND THE GLOBS ARE MATCHED
# HERE. A directory is asked as `<dir>/**` and a file as itself. One type can
# give many globs, eg rg's `sh`, and a question for each glob made the hook
# wait for each one. So each file in the answer is matched here: an include
# glob with no `/` against the file's name, because grep and rg match such a
# glob at any depth, and a glob with a `/` against the file's path. A file that
# the search names is read whatever its include glob says. A search of the
# whole project with no include glob asks nothing here, because the hook's own
# question is about the whole project.
search_reach_names() {
  local name="${1:-$symbol}" reach ask named file glob
  for reach in "${search_reach[@]}"; do
    named=0
    if [ -n "$reach" ] && [ ! -d "$project_root/$reach" ]; then
      ask="$reach"; named=1
    elif [ "${#search_globs[@]}" -eq 0 ] && [ -z "$reach" ]; then
      return 0
    else
      ask="${reach:+$reach/}**"
    fi
    while IFS= read -r file; do
      [ -n "$file" ] || continue
      { [ "$named" = 1 ] || [ "${#search_globs[@]}" -eq 0 ]; } && return 0
      for glob in "${search_globs[@]}"; do
        # The glob is a pattern here, so it stays unquoted.
        # shellcheck disable=SC2053
        case "$glob" in
          */*) [[ "$file" == ${reach:+$reach/}$glob ]] && return 0 ;;
          *) [[ "${file##*/}" == $glob ]] && return 0 ;;
        esac
      done
    done < <(cd "$project_dir" && intent search --context "$name" --path "$ask" --limit 100000 --json 2>/dev/null | jq -r '.groups[].hits[].path' 2>/dev/null)
  done
  return 1
}

# type_globs <type>: print each glob of ripgrep's file type <type>, one to a
# line, as `rg --type-list` gives them, or return 1 when no `rg` is on PATH or
# rg has no such type. The Grep tool runs ripgrep, so its `type` reads the
# same table.
type_globs() {
  local line
  command -v rg >/dev/null 2>&1 || return 1
  line="$(rg --type-list 2>/dev/null | awk -v type="$1" 'index($0, type ": ") == 1 { print substr($0, length(type) + 3) }')"
  [ -n "$line" ] || return 1
  printf '%s\n' "$line" | tr ',' '\n' | sed -e 's/^ *//'
}
