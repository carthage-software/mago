<?php

declare(strict_types=1);

interface Issue3265Creatable
{
    /** @return static */
    public static function create();

    /** @return list<static> */
    public static function all();

    /** @return static|null */
    public function next();
}

abstract class Issue3265Base
{
    /** @return static */
    abstract public static function create();

    /** @return list<static> */
    public static function all()
    {
        return [];
    }

    /** @return static|null */
    public function next()
    {
        return null;
    }
}

/** @consistent-constructor */
class Issue3265Item extends Issue3265Base implements Issue3265Creatable
{
    public static function create()
    {
        return new static();
    }

    public static function all()
    {
        return [new static()];
    }

    public function next()
    {
        return null;
    }

    public function run(): int
    {
        return 1;
    }
}

final class Issue3265FinalItem extends Issue3265Base implements Issue3265Creatable
{
    public static function create()
    {
        return new self();
    }

    public function run(): int
    {
        return 1;
    }
}

function issue_3265(Issue3265Item $item): int
{
    $total = Issue3265Item::create()->run() + Issue3265FinalItem::create()->run() + ($item->next()?->run() ?? 0);
    foreach (Issue3265Item::all() as $one) {
        $total += $one->run();
    }

    return $total;
}
