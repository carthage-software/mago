<?php

declare(strict_types=1);

/** @require-extends RequireCycleB */
trait RequireCycleA
{
    public function run(): void
    {
        parent::run();
        static::run();
    }
}

/** @require-extends RequireCycleA */
trait RequireCycleB
{
}

/** @require-implements RequireCycleJ */
interface RequireCycleI
{
}

/** @require-implements RequireCycleI */
interface RequireCycleJ
{
}

/** @require-implements RequireCycleI */
trait RequiresCyclicInterface
{
    public function run(): void
    {
        static::run();
    }
}
