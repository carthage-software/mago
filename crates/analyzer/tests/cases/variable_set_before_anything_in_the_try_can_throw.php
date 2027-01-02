<?php

declare(strict_types=1);

function undocumented(): int
{
    return rand(0, 9);
}

function set_before_eval(): void
{
    try {
        $code = 'return 1;';
        eval($code);
    } catch (Exception) {
        echo $code;
    }
}

function set_before_require(string $path): void
{
    try {
        $code = 'a';
        $copy = $path;
        require $path;
    } catch (Exception) {
        echo $code;
        echo $copy;
    }
}

function set_before_an_undocumented_call(): void
{
    try {
        $items = ['a' => 1, 'b' => [2, 3]];
        undocumented();
    } catch (Exception) {
        echo count($items);
    }
}

function set_by_the_call(): void
{
    try {
        $number = undocumented();
        undocumented();
    } catch (Exception) {
        // @mago-expect analysis:possibly-undefined-variable
        echo $number;
    }
}

function set_then_unset(): void
{
    try {
        $number = 1;
        unset($number);
        undocumented();
    } catch (Exception) {
        // @mago-expect analysis:possibly-undefined-variable
        echo $number;
    }
}
