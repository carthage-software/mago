<?php

declare(strict_types=1);

final class Counter
{
    public static function reset(): void
    {
        $GLOBALS['count'] = 0;
    }
}

$count = 1;
Counter::reset();

if ($count === 1) {
    echo 'unchanged';
}
