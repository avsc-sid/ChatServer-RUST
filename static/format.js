//format incoming markdown text to html
format = m => {
    //m=m.replaceAll("<","<​").replaceAll(">","​>")
    m = m.replaceAll("@​", "<atsymbol>")
    // m=m.replaceAll(" \\",`<br>`) ok
    // fix latr
    m = m.replaceAll('<span style="background-color:#494d64;other-thing:' + formatName(username.value), '<span style="background-color:#55F')
    m = m.replaceAll("<atsymbol>", "@​")
    let a = m.split(" ")
    for (let i = 0; i < a.length; i++) {
        if (a[i].startsWith('https://')) a[i] = '</font><a href="' + a[i] + '" target="_blank">' + a[i] + '</a><font color="#DDD">'
        if (a[i].startsWith('http://')) a[i] = '</font><a href="' + a[i] + '" target="_blank">' + a[i] + '</a><font color="#DDD">'
        //fixed
        //but i need to fix the other thing somewhere
        //otherwise it wont load
    }
    m = a.join(' ')
    a = null
    return m
}
let noextras = /[^A-Za-z0-9]/g
formatName = m => {
    return m.replace(noextras, "")
}
const formatDate = d => {
    let a = new Date()
    a.setTime(d)
    return a.toLocaleTimeString().replaceAll("AM", "").replaceAll("PM", "")
}