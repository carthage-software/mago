<?php

final class Collector
{
    /** @var list<int> */
    public array $props = [];

    private function add(int $j): void
    {
        $this->props[] = $j;
    }

    public function run(int $n, int $m): void
    {
        for ($i = 0; $i < $n; ++$i) {
            if (count($this->props) >= 32) {
                break;
            }

            for ($j = 0; $j < $m; ++$j) {
                if (count($this->props) >= 32) {
                    break;
                }

                $this->add($j);
            }
        }
    }
}
