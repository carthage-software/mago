<?php

declare(strict_types=1);

final class Holder
{
    public null|string $value = null;
}

function run(): void
{
}

function caught(Holder $holder): void
{
    try {
        run();
    } catch (RuntimeException) {
        $holder->value = 'error';
    }

    if ($holder->value !== null) {
        echo $holder->value;
    }
}

function caught_with_finally(Holder $holder): void
{
    try {
        run();
    } catch (RuntimeException) {
        $holder->value = 'error';
    } finally {
        echo 'done';
    }

    if ($holder->value !== null) {
        echo $holder->value;
    }
}

function caught_twice(Holder $holder): void
{
    try {
        run();
    } catch (RuntimeException) {
        $holder->value = 'error';
    } catch (LogicException) {
        $holder->value = 'logic';
    }

    if ($holder->value !== null) {
        echo $holder->value;
    }
}
