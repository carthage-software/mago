<?php

declare(strict_types=1);

function f(string $o): void
{
    try {
        if ($o === 'a') {
            throw new Exception();
        }
    } catch (Exception) {
    }

    if ($o === 'a') {
        echo 1;
    }
}

function g(string $o, bool $z): void
{
    try {
        if ($o === 'a' || $z) {
            throw new Exception();
        }
    } catch (Exception) {
    }

    if ($o === 'a') {
        echo 2;
    }
}

function catch_leaves(string $o): void
{
    try {
        if ($o === 'a') {
            throw new Exception();
        }
    } catch (Exception) {
        return;
    }

    // @mago-expect analysis:paradoxical-condition
    if ($o === 'a') {
        echo 3;
    }
}
