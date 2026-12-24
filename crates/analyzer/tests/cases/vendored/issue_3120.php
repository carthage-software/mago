<?php

declare(strict_types=1);

namespace Issue3120;

final class Generator
{
    /** @var array<string, mixed> */
    public $data = [];

    /**
     * @return array<string, mixed>
     */
    public function generate()
    {
        return ['a' => 1];
    }
}
