<?php

/** @param array{on_save: callable(int): void, on_load: callable(string): void} $options */
function configure(array $options): void
{
}

/** @param list{callable(int): void, callable(string): void} $handlers */
function handlers(array $handlers): void
{
}

function run(): void
{
    configure([
        'on_save' => function ($id): void {
            echo $id + 1;
        },
        'on_load' => function ($name): void {
            echo strlen($name);
        },
    ]);

    handlers([
        function ($id): void {
            echo $id + 1;
        },
        function ($name): void {
            echo strlen($name);
        },
    ]);
}
