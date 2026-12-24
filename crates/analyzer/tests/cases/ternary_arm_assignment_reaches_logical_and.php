<?php

declare(strict_types=1);

/**
 * @return non-empty-string|null
 */
function ternary_arm_assignment_lookup(string $name): ?string
{
    return $name === '' ? null : $name;
}

/**
 * @param non-empty-string|null $tag
 */
function ternary_arm_assignment_takes_tag(?string $tag): void
{
    echo $tag ?? 'none';
}

function ternary_arm_assignment_reaches_logical_and(bool $enabled, bool $lookup): void
{
    $tag = null;
    if ($enabled && ($lookup ? ($tag = ternary_arm_assignment_lookup('b')) !== null : false)) {
        echo $tag;
    }

    ternary_arm_assignment_takes_tag($tag);

    if ($tag !== null) {
        echo $tag;
    }
}

function ternary_arm_assignment_reaches_logical_and_else(bool $enabled, bool $lookup, bool $other): void
{
    $tag = null;
    if ($enabled && ($lookup ? ($tag = ternary_arm_assignment_lookup('b')) !== null : false) && $other) {
        echo $tag;
    } elseif ($tag !== null) {
        echo $tag;
    }
}
