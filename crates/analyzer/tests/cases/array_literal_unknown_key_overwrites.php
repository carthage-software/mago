<?php

declare(strict_types=1);

/**
 * @return non-empty-array<int, 'first'|'second'>
 */
function numbered(int $start): array
{
    return [$start => 'first', 'second'];
}

/**
 * @return array{'class': 'btn'|'x', ...<string, 'x'>}
 */
function attributes(string $name): array
{
    return ['class' => 'btn', $name => 'x'];
}

function overwritten(string $name): bool
{
    $attributes = ['class' => 'btn', $name => 'x'];

    return $attributes['class'] === 'x';
}
