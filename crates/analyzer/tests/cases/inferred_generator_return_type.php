<?php

declare(strict_types=1);

function maybe_returns(bool $flag): ?int
{
    $generator = (static function (bool $flag) {
        yield 1;
        if ($flag) {
            return 1;
        }
    })($flag);

    foreach ($generator as $_) {
    }

    return $generator->getReturn();
}

/** @return Generator<int, int, mixed, never> */
function endless(): Generator
{
    $generator = static function () {
        yield 1;
        while (true) {
        }
    };

    return $generator();
}
