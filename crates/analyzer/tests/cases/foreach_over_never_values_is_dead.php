<?php

declare(strict_types=1);

/** @param array<string, never> $arr */
function foreach_never_array(array $arr): void
{
    foreach ($arr as $v) {
        echo count($v);
    }
}

/** @param iterable<int, never> $items */
function foreach_never_iterable(iterable $items): void
{
    foreach ($items as $v) {
        echo count($v);
    }
}

/** @param Traversable<int, never> $items */
function foreach_never_traversable(Traversable $items): void
{
    foreach ($items as $v) {
        echo count($v);
    }
}
