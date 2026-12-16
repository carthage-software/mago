<?php

declare(strict_types=1);

interface StaticModel
{
}

/**
 * @template T of StaticModel
 */
abstract class StaticRepository
{
    /** @var T|null */
    public static ?StaticModel $current = null;
}

/**
 * @extends StaticRepository<StaticModel>
 */
final class StaticModelRepository extends StaticRepository
{
}

function static_takes_model(?StaticModel $model): void
{
    echo $model === null ? 'none' : 'some';
}

function static_reads(): void
{
    static_takes_model(StaticRepository::$current);
    static_takes_model(StaticModelRepository::$current);
}

/**
 * @template T
 */
abstract class StaticRegistry
{
    /** @var T|null */
    public static mixed $last = null;
}

function static_takes_int(int $value): void
{
    echo $value;
}

function static_reads_unbounded(): void
{
    // @mago-expect analysis:mixed-argument
    static_takes_int(StaticRegistry::$last);
}
