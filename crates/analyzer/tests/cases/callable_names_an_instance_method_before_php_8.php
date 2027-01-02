<?php

declare(strict_types=1);

class CallableOnPhp7
{
    public function instance(): string
    {
        return 'instance';
    }
}

function takes_a_callable_on_php_7(callable $callback): void
{
    $callback();
}

function calls_on_php_7(): void
{
    $name = CallableOnPhp7::class . '::instance';
    echo $name();
    takes_a_callable_on_php_7([CallableOnPhp7::class, 'instance']);
}
