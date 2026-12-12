<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @implements IteratorAggregate<int, T>
 */
abstract class OwnIteratorPeriod implements IteratorAggregate
{
    /**
     * @return Traversable<int, T>
     */
    abstract public function getIterator(): Traversable;
}

/**
 * @extends OwnIteratorPeriod<DateTimeInterface>
 */
final class OwnIteratorDatePeriod extends OwnIteratorPeriod
{
    /**
     * @return Generator<int, DateTime>
     */
    public function getIterator(): Generator
    {
        yield new DateTime();
    }
}

final class OwnIteratorUser
{
    public function name(): string
    {
        return 'user';
    }
}

/**
 * @implements IteratorAggregate<int, OwnIteratorUser>
 */
final class OwnIteratorUsers implements IteratorAggregate
{
    public function getIterator(): Traversable
    {
        return new ArrayIterator([new OwnIteratorUser()]);
    }
}

function own_iterator_dates(OwnIteratorDatePeriod $period): void
{
    foreach ($period as $date) {
        $date->modify('+1 day');
    }
}

function own_iterator_users(OwnIteratorUsers $users): void
{
    foreach ($users as $user) {
        echo $user->name();
    }
}
