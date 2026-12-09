<?php

declare(strict_types=1);

function takes_int(int $value): int
{
    return $value;
}

function strict(int $count): int
{
    // @mago-expect analysis:redundant-comparison,redundant-condition
    if ($count !== 0.0) {
        return takes_int($count);
    }

    return 0;
}

/**
 * @param int<0, 10> $count
 *
 * @return int(2)
 */
function loose(int $count): int
{
    if ($count == 2.0) {
        return $count;
    }

    return 2;
}

/**
 * @return int(0)
 */
function zero(int $count): int
{
    if ($count == 0.0) {
        return $count;
    }

    return 0;
}
