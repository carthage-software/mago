<?php

declare(strict_types=1);

enum Level: int
{
    case Low = 1;
    case High = 2;
}

enum Color: int
{
    case Red = 1;
}

function compare_enums(Level $level, Color $color): void
{
    // @mago-expect analysis:redundant-comparison
    var_dump(Level::High > $level);
    // @mago-expect analysis:redundant-comparison
    var_dump(Level::Low < Level::High);
    // @mago-expect analysis:redundant-comparison
    var_dump(Level::Low <= Level::High);
    // @mago-expect analysis:redundant-comparison
    var_dump($level >= $color);
    // @mago-expect analysis:redundant-comparison
    var_dump($level < 2);

    var_dump(Level::High >= $level);
    var_dump(Level::High <=> $level);
}

/** @return 1 */
function order_of_two_enums(Level $level, Color $color): int
{
    return $level <=> $color;
}
