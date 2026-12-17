<?php

declare(strict_types=1);

trait OtherFileSlugs
{
    public function slugOf(string $value): string
    {
        if (!method_exists($this, 'slug')) {
            return $value;
        }

        return $this->slug($value);
    }
}
