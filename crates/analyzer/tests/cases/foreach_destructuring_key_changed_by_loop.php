<?php

declare(strict_types=1);

/**
 * @param list<array{a: int, b: string}> $rows
 *
 * @return list<int|string>
 */
function foreach_destructuring_key_changed_by_loop(array $rows): array
{
    $items = [];
    $key = 'a';
    foreach ($rows as [$key => $item]) {
        if (is_string($item)) {
            $items[] = $item;
        } else {
            $items[] = $item;
        }

        $key = 'b';
    }

    return $items;
}

/**
 * @param list<list{int, string}> $pairs
 */
function foreach_destructuring_key_incremented(array $pairs): void
{
    $index = 0;
    foreach ($pairs as [$index++ => $value]) {
        if (is_string($value)) {
            echo $value;
        }
    }

    if ($index > 1) {
        echo $index;
    }
}
