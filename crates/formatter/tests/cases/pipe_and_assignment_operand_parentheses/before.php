<?php

$a = $b |> ($c |> $d);
$a = $b |> $c |> $d;
$a = clone ($b |> $c);
$a = clone ($b = $c);
$a = clone ($b ??= $c);
