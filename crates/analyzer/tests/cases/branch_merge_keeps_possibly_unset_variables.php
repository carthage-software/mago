<?php

function take(string $x): void
{
    echo $x;
}

function a(bool $c): void
{
    $x = 'a';
    if ($c) {
        foreach ([1, 2] as $i) {
            unset($x);
        }
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

function b(): void
{
    $x = 'a';
    foreach ([1, 2] as $i) {
        unset($x);
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

function c(bool $c, bool $d): void
{
    $x = 'a';
    if ($c) {
        if ($d) {
            unset($x);
        }
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

function d(bool $c): void
{
    $x = 'a';
    if ($c) {
        unset($x);
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

/** @param list<int> $l */
function e(bool $c, array $l): void
{
    $x = 'a';
    if ($c) {
        foreach ($l as $_) {
            unset($x);
        }
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

function f(bool $c, bool $d): void
{
    $x = 'a';
    if ($c) {
        while (rand() > 2) {
            unset($x);
        }
    } else {
        echo 1;
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

function g(int $c, bool $d): void
{
    $x = 'a';
    switch ($c) {
        case 1:
            if ($d) {
                unset($x);
            }
            break;
        default:
            echo 1;
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

function h(bool $c, bool $d): void
{
    $x = 'a';
    if ($c) {
        echo 1;
    } else {
        if ($d) {
            unset($x);
        }
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

function i(bool $c, bool $d): void
{
    $x = 'a';
    if ($c) {
        if ($d) {
            unset($x);
        }
        $x = 'b';
    }
    take($x);
}

function j(bool $c, bool $d): void
{
    $x = 'a';
    if ($c) {
        if ($d) {
            unset($x);
        }
        if (isset($x)) {
            take($x);
        } else {
            return;
        }
    }
    take($x);
}

function k(): void
{
    $x = 'a';
    do {
        unset($x);
    } while (rand() > 3);
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

function l(bool $c): void
{
    $x = 'a';
    foreach ([1, 2] as $i) {
        if ($c) {
            unset($x);
        }
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

function m(): void
{
    $x = 'a';
    foreach ([1, 2] as $i) {
        if ($i === 1) {
            continue;
        }
        unset($x);
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

function n(): void
{
    $x = 'a';
    foreach ([1, 2] as $i) {
        if (rand() > 2) {
            break;
        }
        unset($x);
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}

function o(): void
{
    $x = 'a';
    for ($i = 0; $i < 3; $i++) {
        unset($x);
        $x = 'b';
    }
    take($x);
}

function p(bool $c, bool $d): void
{
    $x = 'a';
    try {
        if ($c) {
            if ($d) {
                unset($x);
            }
        }
    } catch (Exception) {
        echo 1;
    }
    /** @mago-expect analysis:possibly-undefined-variable */
    take($x);
}
