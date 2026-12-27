<?php

declare(strict_types=1);

namespace ImmutableDocblocks;

/** @psalm-immutable */
final class Money
{
    public int $amount = 0;

    public string $currency;

    public static int $created = 0;

    public function __construct(int $amount, string $currency)
    {
        $this->amount = $amount;
        $this->currency = $currency;
        self::$created++;
    }

    public function withAmount(int $amount): self
    {
        $money = clone $this;
        $money->amount = $amount;

        return $money;
    }

    public function add(int $amount): void
    {
        $this->amount += $amount; // @mago-expect analysis:invalid-property-write
    }
}

/** @readonly */
final class Point
{
    public function __construct(
        public int $x,
        public int $y,
    ) {}
}

/** @immutable */
final class Document
{
    /** @phpstan-allow-private-mutation */
    public int $reads = 0;

    public function __construct(
        public string $text,
    ) {}

    public function read(): string
    {
        $this->reads++;

        return $this->text;
    }
}

final class Counter
{
    /** @phpstan-readonly-allow-private-mutation */
    public int $count = 0;

    /**
     * @readonly
     * @phpstan-allow-private-mutation
     */
    public int $total = 0;

    public function increment(): void
    {
        $this->count++;
        $this->total += 1;
    }
}

final class LoudCounter
{
    /** @immutable */
    public int $volume = 3;

    public function louder(): void
    {
        $this->volume++; // @mago-expect analysis:invalid-property-write
    }
}

$money = new Money(1, 'TND');
$money->amount = 5; // @mago-expect analysis:invalid-property-write
Money::$created = 0;

$point = new Point(1, 2);
$point->x = 3; // @mago-expect analysis:invalid-property-write

$document = new Document('');
$document->text = 'a'; // @mago-expect analysis:invalid-property-write
$document->reads = 0; // @mago-expect analysis:invalid-property-write

$counter = new Counter();
if ($counter->count === 0) {
    $counter->increment();

    \Mago\confirm($counter->count, 'int');
}

$counter->count = 1; // @mago-expect analysis:invalid-property-write
$counter->total = 1; // @mago-expect analysis:invalid-property-write
