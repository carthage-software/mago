<?php

declare(strict_types=1);

/** @param 'd'|'x' $type */
function isset_chain_takes_width(string $type): void
{
    echo $type;
}

/** @param int<1, 2> $size */
function isset_chain_takes_size(int $size): void
{
    echo $size;
}

final class IssetChainWidths
{
    private const WIDTHS = [
        'd' => [1 => 4, 2 => 6],
        'x' => [1 => 2, 2 => 4],
    ];

    /** @param 'a'|'d'|'x' $type */
    public function fromPattern(string $type, int $size): null|int
    {
        if (!isset(self::WIDTHS[$type][$size])) {
            return null;
        }

        isset_chain_takes_size($size);
        isset_chain_takes_width($type);

        return self::WIDTHS[$type][$size];
    }
}
