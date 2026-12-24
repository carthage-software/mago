<?php

declare(strict_types=1);

final class State
{
    /** @var list<string> */
    public array $vars = [];

    public function add(): void
    {
        $this->vars[] = 'x';
    }
}

function called(State $state): void
{
    $state->vars = [];
    $write = static function () use ($state): void {
        $state->vars[] = 'x';
    };
    $write();

    if ($state->vars) {
        echo 'written';
    }
}

function passed(State $state): void
{
    $state->vars = [];
    array_map(static function (int $i) use ($state): int {
        $state->add();

        return $i;
    }, [1]);

    if ($state->vars) {
        echo 'written';
    }
}

function arrow(State $state): void
{
    $state->vars = [];
    $write = static fn(): array => $state->vars = ['x'];
    $write();

    if ($state->vars) {
        echo 'written';
    }
}

final class Service
{
    /** @var list<int> */
    public array $items = [];

    public function run(): void
    {
        $this->items = [];
        $write = function (): void {
            $this->items[] = 1;
        };
        $write();

        if ($this->items) {
            echo 'written';
        }
    }
}
