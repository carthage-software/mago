<?php

declare(strict_types=1);

/**
 * @param list<string> $items
 * @return non-empty-list<string>
 */
function found_strict(array $items, string $needle): array
{
    if (in_array($needle, $items, true)) {
        return $items;
    }

    return ['default'];
}

/**
 * @param list<string> $items
 * @return non-empty-list<string>
 */
function found_loose(array $items, string $needle): array
{
    if (in_array($needle, $items)) {
        return $items;
    }

    return ['default'];
}

/**
 * @param list<string> $left
 * @return non-empty-list<string>
 */
function found_either(array $left, string $a, string $b): array
{
    if (in_array($a, $left, true) || in_array($b, $left, true)) {
        return $left;
    }

    return ['default'];
}

/**
 * @param non-empty-list<non-empty-string> $groups
 * @return non-empty-list<non-empty-string>
 */
function unique(array $groups): array
{
    $unique = [];
    foreach ($groups as $group) {
        if (in_array($group, $unique, true)) {
            continue;
        }

        $unique[] = $group;
    }

    return $unique;
}

/**
 * @param list<string> $items
 * @return non-empty-list<string>
 */
function not_found(array $items, string $needle): array
{
    if (!in_array($needle, $items, true)) {
        // @mago-expect analysis:invalid-return-statement
        return $items;
    }

    return ['found'];
}

/**
 * @param list<string> $left
 * @param list<string> $right
 * @return non-empty-list<string>
 */
function different_haystacks(array $left, array $right, string $a, string $b): array
{
    if (in_array($a, $left, true) || in_array($b, $right, true)) {
        // @mago-expect analysis:invalid-return-statement
        return $left;
    }

    return ['default'];
}

/**
 * @param list<string> $items
 * @return non-empty-list<string>
 */
function either_flag(array $items, string $needle, bool $flag): array
{
    if (in_array($needle, $items, true) || $flag) {
        // @mago-expect analysis:invalid-return-statement
        return $items;
    }

    // @mago-expect analysis:invalid-return-statement
    return $items;
}

/**
 * @param list<string> $items
 * @return non-empty-list<string>
 */
function popped(array $items, string $needle): array
{
    if (in_array($needle, $items, true) && array_pop($items) === $needle) {
        // @mago-expect analysis:invalid-return-statement
        return $items;
    }

    return ['default'];
}

/**
 * @param non-empty-list<string> $types
 */
function already_non_empty(array $types): ?bool
{
    if (in_array('null', $types, true) || in_array('mixed', $types, true)) {
        return null;
    }

    if (in_array('true', $types, true)) {
        return true;
    }

    return false;
}

/**
 * @param non-empty-list<int> $l
 * @param positive-int $p
 */
function count_already_non_empty(array $l, int $p): void
{
    if (count($l) === $p) {
        echo 1;
    }
}
