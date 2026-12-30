<?php

declare(strict_types=1);

namespace ReadonlyDocblock;

abstract class Shape
{
    /** @readonly */
    protected int $sides = 0;

    /** @readonly */
    public string $name = '';

    public function __construct() {}
}

final class Square extends Shape
{
    protected int $sides = 4;

    public function __construct()
    {
        parent::__construct();

        $this->name = 'square';
        $this->name .= '!';
    }
}

trait HasLabel
{
    public string $label = '';
}

final class Labelled
{
    use HasLabel;

    /** @readonly */
    public string $label = '';
}

final class Basket
{
    /**
     * @var array<string, int>
     *
     * @readonly
     */
    public array $items = [];

    /** @readonly */
    public int $total = 0;

    /** @readonly */
    public null|string $summary = null;

    /** @param array<string, int> $items */
    public function __construct(array $items)
    {
        foreach ($items as $name => $price) {
            $this->items[$name] = $price;
            $this->total += $price;
        }

        unset($this->items['free']);
        $this->reset();
    }

    public function __clone()
    {
        $this->reset();
    }

    private function reset(): void
    {
        $this->summary = null;
    }

    public function summary(): string
    {
        return $this->summary ??= "{$this->total}";
    }

    public function withTotal(int $total): self
    {
        $clone = clone $this;
        $clone->total = $total;

        return $clone;
    }

    public function add(string $name, int $price): void
    {
        $this->items[$name] = $price; // @mago-expect analysis:invalid-property-write
        $this->total += $price; // @mago-expect analysis:invalid-property-write
        unset($this->items['other']); // @mago-expect analysis:invalid-unset
    }

    public function copyTo(self $other): void
    {
        $other->total = $this->total; // @mago-expect analysis:invalid-property-write
    }
}

$basket = new Basket(['apple' => 3]);
$basket->total = 5; // @mago-expect analysis:invalid-property-write
unset($basket->total); // @mago-expect analysis:invalid-unset
