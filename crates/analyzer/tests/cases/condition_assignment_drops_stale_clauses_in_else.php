<?php

declare(strict_types=1);

function stale_clause_get(string $name): ?string
{
    return $name === '' ? null : $name;
}

function stale_clause_and_elseif(bool $x): void
{
    $tag = stale_clause_get('a');
    $has = $tag !== null;
    if ($x && ($tag = stale_clause_get('b')) === 'b') {
        echo 1;
    } elseif ($has && $tag === null) {
        echo 2;
    }
}

function stale_clause_or_else(bool $x): void
{
    $tag = stale_clause_get('a');
    $has = $tag !== null;
    if ($x || ($tag = stale_clause_get('b')) === 'b') {
        echo 1;
    } else {
        if ($has && $tag === null) {
            echo 2;
        }
    }
}
