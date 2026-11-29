<?php

declare(strict_types=1);

/**
 * @param array<string, array{u: bool}> $a
 */
function coalesce_false_nested_offset(array $a): void
{
    if ($a['k']['u'] ?? false) {
        echo 1;
    }

    if (isset($a['k'])) {
        echo 2;
    }
}

/**
 * @param array<string, bool> $a
 */
function coalesce_false_offset(array $a): void
{
    if ($a['k'] ?? false) {
        echo 1;
    }

    if (isset($a['k'])) {
        echo 2;
    }
}

/**
 * @param array<string, array{u: bool}> $a
 */
function not_empty_nested_offset(array $a): void
{
    if (!empty($a['k']['u'])) {
        echo 1;
    } elseif (isset($a['k'])) {
        echo 2;
    }
}

/**
 * @param array<string, array{u: bool}> $a
 */
function coalesce_false_nested_offset_true_branch(array $a): bool
{
    if ($a['k']['u'] ?? false) {
        return $a['k']['u'];
    }

    return false;
}
