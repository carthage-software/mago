<?php

declare(strict_types=1);

enum ForeachKeysKind: string
{
    case A = 'a';
    case B = 'b';
}

/** @param non-empty-list<'a'|'b'> $names */
function foreach_keys_from_open_lists_stay_optional(array $names): bool
{
    $seen = [];
    foreach ($names as $name) {
        $seen[$name] = true;
    }

    return $seen['b']; // @mago-expect analysis:possibly-undefined-string-array-index,nullable-return-statement,invalid-return-statement
}

function foreach_keys_from_literal_lists_are_set(): bool
{
    $seen = [];
    foreach (['a', 'b'] as $name) {
        $seen[$name] = true;
    }

    return $seen['b'];
}

function foreach_keys_from_enum_cases_are_set(ForeachKeysKind $kind): int
{
    $counts = [];
    foreach (ForeachKeysKind::cases() as $case) {
        $counts[$case->value] = 0;
    }

    return $counts[$kind->value];
}
