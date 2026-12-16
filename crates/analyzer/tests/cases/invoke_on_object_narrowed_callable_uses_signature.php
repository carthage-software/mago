<?php

/** @param callable(int): string $c */
function invoked(callable $c): string
{
    if (is_object($c)) {
        return $c->__invoke(1);
    }

    return '';
}

/** @param callable(int, int=): void $c */
function too_few(callable $c): void
{
    if (is_object($c)) {
        // @mago-expect analysis:too-few-arguments
        $c->__invoke();
    }
}

/** @param callable(int): string $c */
function wrong_argument(callable $c): void
{
    if (is_object($c)) {
        // @mago-expect analysis:invalid-argument
        $c->__invoke('x');
    }
}
