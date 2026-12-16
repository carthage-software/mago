<?php

/** @param array{k?: list<int>} $a */
function push_maybe_missing(array $a): void
{
    // @mago-expect analysis:possibly-null-argument
    array_push($a['k'], 1);
}

/** @param array{k?: list<int>} $a */
function push_guarded(array $a): void
{
    if (isset($a['k'])) {
        array_push($a['k'], 1);
    }
}

/** @param array{k?: list<int>} $a */
function match_maybe_missing(array $a): void
{
    preg_match('/x/', 'x', $a['k']);
}

/** @param array<string, list<int>> $a */
function push_generic(array $a): void
{
    array_push($a['k'], 1);
}
