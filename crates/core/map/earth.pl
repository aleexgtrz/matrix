# Makes earth.map, the countries of the world on a grid of half degrees, for the wallpaper.
#   perl earth.pl ne_50m_admin_0_countries.geojson earth.map
# The map is from Natural Earth (naturalearthdata.com), which is in the public domain.
#
# What is in it: how many countries there are (one byte), then for each its two letters and the longitude and
# latitude of its middle in hundredths of a degree (two bytes each, signed), then the grid from the north west,
# row by row, as pairs of bytes: a country, counted from one, or zero for the sea, and how many cells it goes on.
use strict; use warnings; use JSON::PP;
my ($W, $H) = (720, 360);
open my $in, '<', $ARGV[0] or die $!; local $/; my $world = decode_json(<$in>);
my (@grid, @names, @small, %most); $#grid = $W * $H - 1; $_ = 0 for @grid;
for my $c (sort { $a->{properties}{ADMIN} cmp $b->{properties}{ADMIN} } @{$world->{features}}) {
    my $p = $c->{properties};
    my $code = $p->{ISO_A2_EH} =~ /^[A-Z]{2}$/ ? $p->{ISO_A2_EH} : '--';
    push @names, pack('a2 s< s<', $code, map { int($_ * 100) } $p->{LABEL_X}, $p->{LABEL_Y});
    my ($n, $cells) = (scalar @names, 0);
    my $g = $c->{geometry};
    for my $poly ($g->{type} eq 'Polygon' ? $g->{coordinates} : @{$g->{coordinates}}) {
        for my $y (0 .. $H - 1) {
            my $lat = 90 - ($y + 0.5) / 2; my @x;
            for my $ring (@$poly) {
                for my $i (1 .. $#$ring) {
                    my ($a, $b) = ($ring->[$i - 1], $ring->[$i]);
                    next if ($a->[1] > $lat) == ($b->[1] > $lat);
                    push @x, $a->[0] + ($lat - $a->[1]) / ($b->[1] - $a->[1]) * ($b->[0] - $a->[0]);
                }
            }
            @x = sort { $a <=> $b } @x;
            while (my ($from, $to) = splice @x, 0, 2) {
                for my $x (0 .. $W - 1) {
                    my $lon = ($x + 0.5) / 2 - 180;
                    if ($lon >= $from && $lon < $to) { $grid[$y * $W + $x] = $n; $cells++ }
                }
            }
        }
    }
    push @small, [int((90 - $p->{LABEL_Y}) * 2) * $W + int(($p->{LABEL_X} + 180) * 2), $n] if $cells < 4;
    # Islands far away may have the letters of the country they belong to. The largest keeps them.
    if ($code ne '--') {
        my $other = $most{$code};
        if ($other) { substr($names[($other->[0] < $cells ? $other->[1] : $n) - 1], 0, 2) = '--' }
        $most{$code} = [$cells, $n] if !$other || $other->[0] < $cells;
    }
}
# Even the smallest is somewhere, and not under its neighbours.
my %taken;
for (@small) {
    my ($at, $n) = @$_;
    $at++ while $taken{$at};
    $taken{$at} = 1;
    $grid[$at] = $n;
}
open my $out, '>', $ARGV[1] or die $!; binmode $out;
print $out pack('C', scalar @names), @names;
my $i = 0;
while ($i < @grid) {
    my $n = 1; $n++ while $n < 255 && $i + $n < @grid && $grid[$i + $n] == $grid[$i];
    print $out pack('CC', $grid[$i], $n); $i += $n;
}
