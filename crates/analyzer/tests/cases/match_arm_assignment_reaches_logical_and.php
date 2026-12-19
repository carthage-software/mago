<?php

declare(strict_types=1);

/**
 * @return non-empty-string|null
 */
function match_arm_assignment_lookup(string $name): ?string
{
    return $name === '' ? null : $name;
}

function match_arm_assignment_reaches_elseif(bool $enabled, bool $lookup, bool $fallback): void
{
    $tag = match_arm_assignment_lookup('a');

    if ($tag === null && $enabled) {
        echo 1;
    } elseif ($enabled && match (true) {
        $lookup => ($tag = match_arm_assignment_lookup('b')) === null,
        default => $fallback,
    } && $tag === null) {
        echo 2;
    }
}

function match_arm_assignment_reaches_logical_and(bool $enabled, bool $lookup): void
{
    $tag = null;
    if ($enabled && match (true) {
        $lookup => ($tag = match_arm_assignment_lookup('b')) !== null,
        default => false,
    }) {
        echo $tag;
    }

    if ($tag !== null) {
        echo $tag;
    }
}
