<?php

declare(strict_types=1);

/**
 * @param array<string, string> $map
 *
 * @return array<string, string>
 */
function compare_map_item(array $map): array
{
    if ($map['a'] === null) {
        echo 'missing';
    }

    if (null !== $map['b']) {
        echo $map['b'];
    } else {
        echo 'missing';
    }

    if (is_null($map['c'])) {
        echo 'missing';
    }

    echo $map['a'] ?? 'default';

    return $map;
}

/** @param list<string> $list */
function compare_list_item(array $list): string
{
    if ($list[3] === null) {
        return 'missing';
    }

    return $list[3];
}

/** @param list<string|null> $list */
function length_after_a_null_item(array $list): bool
{
    return $list[3] === null && count($list) > 3;
}

/** @param array{name: string} $shape */
function compare_known_item(array $shape): bool
{
    // @mago-expect analysis:redundant-condition-given-docblock-type
    return $shape['name'] === null;
}
