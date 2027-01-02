<?php

declare(strict_types=1);

function throwable_error(Error $error): void {}

function throwable_exception(Exception $error): void {}

function not_an_exception(Throwable $error): void
{
    if (!$error instanceof Exception) {
        throwable_error($error);
    }
}

function not_an_error(Throwable $error): void
{
    if (!$error instanceof Error) {
        throwable_exception($error);
    }
}

function not_a_runtime_exception(Throwable $error): void
{
    if (!$error instanceof RuntimeException) {
        \Mago\confirm($error, 'Throwable');
    }
}
